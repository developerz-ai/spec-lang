//! A [`Landing`] as text for a person, as Markdown for a pull request and as the result of a reply.

use super::short::{cut, line};
use super::weaker::in_a_row;
use super::word::TRAILER;
use super::{Landing, Verdict, Weaker, Word};
use crate::diff::{Guess, Named, Turn, Witness, code, plain};
use crate::reply::Reply;
use spec_lang_testing::Status;
use spec_lang_wire::{Json, Object, shown};

impl Verdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Verdict::Lands => "lands",
            Verdict::Weaker => "weaker",
            Verdict::Red => "red",
        }
    }
}

/// `passes now, and did not: refund(1, today: 31)`.
fn turned(w: &Witness) -> &'static str {
    match w.turn() {
        Some(Turn::ShutsOut) => "passed, and does not now",
        _ => "passes now, and did not",
    }
}

/// Of those that say the same the first, with a line that names the others.
fn alike<'a, T>(all: &'a [T], of: impl Fn(&'a T) -> (String, &'a Named)) -> Vec<(&'a T, Option<String>)> {
    let mut out: Vec<(&T, String, Vec<String>)> = Vec::new();
    for one in all {
        let (says, is) = of(one);
        match out.iter_mut().find(|(_, x, _)| *x == says) {
            Some((_, _, others)) => others.push(format!("`{}`", is.decl)),
            None => out.push((one, says, Vec::new())),
        }
    }
    let line = |others: Vec<String>| {
        (!others.is_empty()).then(|| format!("and {} more like it: {}", others.len(), in_a_row(&others)))
    };
    out.into_iter().map(|(one, _, others)| (one, line(others))).collect()
}

/// What is said of a declaration but for its input and its runs: that alone tells it from another one.
fn said((is, how): &(Named, String)) -> (String, &Named) {
    let lines: Vec<&str> = how.lines().collect();
    let says = match &lines[..] {
        [one] if one.starts_with("compared in ") => "compared".into(),
        [first, ..] if first.starts_with("through ") => first.split(": ").next().unwrap_or_default().to_string(),
        [before @ .., last] if !before.is_empty() && !last.starts_with("nor ") => before.join("\n"),
        _ => how.clone(),
    };
    (says, is)
}

impl Weaker {
    /// The same of one that refuses more.
    fn said(&self) -> (String, &Named) {
        let says = match self.what.first() {
            Some(leans) if leans.starts_with("it leans on ") => leans.clone(),
            Some(_) => self.what.join("\n"),
            None => self.is.decl.clone(),
        };
        (says, &self.is)
    }

    fn text(&self) -> String {
        let mut out = format!("  {}  {}  {}", self.is.decl, self.is.kind, self.is.at).trim_end().to_string() + "\n";
        out.extend(self.what.iter().map(|what| format!("    {}\n", cut(what))));
        for w in &self.shown {
            out += &format!("    {}: {}\n", turned(w), cut(&line(w)));
            out.extend(w.details().iter().map(|line| format!("      {}\n", cut(line))));
        }
        out.extend(self.looked.iter().map(|looked| format!("    {}\n", cut(looked))));
        out.extend(self.word.iter().map(|word| format!("    said in {}: {}\n", word.commit, word.why)));
        out
    }

    /// `tick`: whether somebody has said why, `[x] `.
    fn markdown(&self, tick: &str) -> String {
        let mut out = format!("- {tick}**{}** ({})\n", code(&self.is.decl), self.is.kind);
        out.extend(self.what.iter().map(|what| format!("  - {}\n", plain(what))));
        for w in &self.shown {
            let mut place = w.clone();
            place.differs.clear();
            let place = place.details();
            let place = place.iter().map(|line| format!(", {}", plain(line))).collect::<String>();
            out += &format!("  - {}: {}{place}\n", turned(w), code(&line(w)));
        }
        out.extend(self.looked.iter().map(|looked| format!("  - {}\n", plain(looked))));
        out.extend(self.word.iter().map(|word| format!("  - said in {}: {}\n", word.commit, plain(&word.why))));
        out
    }

    fn json(&self) -> Object {
        let turned = |turn: Turn| {
            let all: Json = self.shown.iter().filter(|w| w.turn() == Some(turn)).map(Witness::json).collect();
            Some(all).filter(|all| all.as_arr().is_some_and(|all| !all.is_empty()))
        };
        self.is
            .json()
            .set("what", &self.what)
            .set_opt("passesNow", turned(Turn::LetsIn))
            .set_opt("refusedNow", turned(Turn::ShutsOut))
            .set_opt("looked", self.looked.as_ref())
    }
}

impl Word {
    fn json(&self) -> Object {
        Object::new().set("commit", &self.commit).set("of", &self.of).set("why", &self.why).set("old", self.is_old)
    }
}

/// The command that says in the lock file what is guessed.
fn written_down(g: &Guess) -> String {
    format!("spec-lang edit --renamed {} --to {}", g.then, g.now)
}

/// `1 is weaker`, `2 are weaker`.
fn are(n: usize) -> String {
    format!("{n} {}", if n == 1 { "is" } else { "are" })
}

impl Landing {
    fn unsaid(&self) -> Vec<&Weaker> {
        self.weaker.iter().filter(|w| w.word.is_none()).collect()
    }

    /// The names of the checks that do not pass.
    fn red(&self) -> Vec<String> {
        let checks = self.tested.report.checks.iter();
        checks.filter(|c| c.status != Status::Pass && !c.blocked_by_foreign()).map(|c| c.name.clone()).collect()
    }

    /// What was red without this change.
    fn already_red(&self) -> Option<String> {
        let all: Vec<String> = self.red_before.iter().map(|decl| format!("`{decl}`")).collect();
        (!all.is_empty()).then(|| format!("red at {} too, before this change: {}", self.base, all.join(", ")))
    }

    /// `1 is written otherwise and 2 are not compared: look at them`: what a check would have to say that nobody wrote.
    fn left_to_look_at(&self) -> Option<String> {
        let all = [
            (self.by_runs.len(), ["is written otherwise", "are written otherwise"]),
            (self.uncompared.len(), ["is not compared", "are not compared"]),
            (self.round.len(), ["new way round a guard", "new ways round a guard"]),
        ];
        let left = all.iter().filter(|(n, _)| *n > 0);
        let left: Vec<String> = left.map(|(n, how)| format!("{n} {}", how[usize::from(*n > 1)])).collect();
        let them = if all.iter().map(|(n, _)| n).sum::<usize>() == 1 { "it" } else { "them" };
        (!left.is_empty()).then(|| format!("{}: look at {them}", in_a_row(&left)))
    }

    /// The verdict in a line.
    fn says(&self) -> String {
        let blocked = self.tested.report.checks.iter().filter(|c| c.blocked_by_foreign()).count();
        let pass = if blocked == 0 { String::new() } else { format!(" but for {blocked} that nobody can run here") };
        match (self.verdict(), self.weaker.len()) {
            (Verdict::Red, _) => format!("does not land: {} red", are(self.red().len())),
            (Verdict::Weaker, _) => {
                format!("does not land yet: {} weaker, and no commit says why", are(self.unsaid().len()))
            }
            (Verdict::Lands, _) if self.before.is_none() && self.weaker.is_empty() => {
                format!("lands: the checks pass{pass}; no program was there before to compare it with")
            }
            (Verdict::Lands, 0) => match self.left_to_look_at() {
                Some(left) => format!("lands: the checks pass{pass}; nothing was found weaker, and {left}"),
                None => format!("lands: the checks pass{pass}, and nothing was found weaker"),
            },
            (Verdict::Lands, n) => {
                let left = self.left_to_look_at().map(|left| format!("; {left}")).unwrap_or_default();
                format!("lands: the checks pass{pass}, and of what is weaker a commit says why ({n}){left}")
            }
        }
    }

    /// The command that says what nobody has said, to be filled in.
    fn command(&self) -> Option<String> {
        let unsaid = self.unsaid();
        let trailer = |w: &&Weaker| format!(" \\\n  --trailer '{TRAILER}: {}: <why>'", w.is.decl);
        (!unsaid.is_empty())
            .then(|| format!("git commit --allow-empty -m 'Say why'{}", unsaid.iter().map(trailer).collect::<String>()))
    }

    /// The command that says where the first that is gone went, to be filled in.
    fn under_another_name(&self) -> Option<String> {
        let gone = self.unsaid().into_iter().find(|w| w.gone)?;
        Some(format!("spec-lang edit --renamed {} --to <its name now>", gone.is.decl))
    }

    /// What is neither red nor weaker, a line each.
    fn also(&self) -> Vec<String> {
        let files: Vec<String> = self.uncommitted.iter().map(|path| format!("`{}`", shown(path))).collect();
        let judged = "is judged as it is on disk, and the last commit has it otherwise";
        let mut out: Vec<String> = files.iter().map(|file| format!("{file} {judged}")).collect();
        out.extend(self.stronger.iter().map(|(is, how)| format!("{} {}: {how}", is.kind, is.decl)));
        out.extend(self.wider.iter().map(|(is, how)| format!("{} {} {how}", is.kind, is.decl)));
        let renamed =
            |[then, now]: &[String; 2]| format!("{now} is `{then}` under another name: the lock file says so");
        out.extend(self.renamed.iter().map(renamed));
        out.extend(self.taken.iter().map(|g| {
            let how = if g.is_only { "is taken to be" } else { "may be, and was held against," };
            format!("{} {how} `{}` under another name: `{}` writes it down", g.now, g.then, written_down(g))
        }));
        out.extend(self.unheard.iter().map(|Word { commit, of, why, is_old }| match (why.is_empty(), is_old) {
            (true, _) => format!("commit {commit} names `{of}`, and the reason is still to be written"),
            (_, true) => format!("commit {commit} says why `{of}` is weaker, and what is weaker is another one since"),
            _ => format!("commit {commit} says why `{of}` is weaker, and nothing of that name is"),
        }));
        out
    }

    pub fn text(&self) -> String {
        let mut out = self.already_red().map(|line| line + "\n").unwrap_or_default();
        out += &format!("against {}\n", self.base);
        let sources = &self.suite.loaded.program.prog.sources;
        for c in &self.tested.report.checks {
            if c.status != Status::Pass && !c.blocked_by_foreign() {
                out += &format!("\n{}\n", c.name);
                out.extend(
                    c.diag
                        .iter()
                        .flat_map(|d| d.human(sources).lines().map(|l| format!("  {l}\n")).collect::<Vec<_>>()),
                );
            }
        }
        let weaker = |said: bool| self.weaker.iter().filter(move |w| w.word.is_some() == said).map(Weaker::text);
        let named = |all: &[(Named, String)]| -> String {
            let one = |(is, how): &(Named, String)| {
                let how: String = how.lines().map(|line| format!("    {}\n", cut(line))).collect();
                format!("  {}\n{how}", format!("{}  {}  {}", is.decl, is.kind, is.at).trim_end())
            };
            let more = |more: Option<String>| more.map(|more| format!("    {more}\n")).unwrap_or_default();
            alike(all, said).into_iter().map(|(x, others)| one(x) + &more(others)).collect()
        };
        let tighter = alike(&self.tighter, Weaker::said)
            .into_iter()
            .map(|(w, others)| w.text() + &others.map(|others| format!("    {others}\n")).unwrap_or_default());
        for (title, of) in [
            ("weaker, and no commit says why", weaker(false).collect()),
            ("weaker, and said to be", weaker(true).collect()),
            ("not compared", named(&self.uncompared)),
            ("refuses more", tighter.collect()),
            ("answers otherwise", named(&self.answers)),
            ("written otherwise, and no difference found", named(&self.same)),
        ] {
            if !of.is_empty() {
                out += &format!("\n{title}\n{of}");
            }
        }
        let also = self.also();
        if !also.is_empty() {
            out += &format!("\nalso\n{}", also.iter().map(|line| format!("  {line}\n")).collect::<String>());
        }
        out += &format!("\n{}\n{}\n", self.tested.report.summary(), self.says());
        if let Some(command) = self.command().filter(|_| self.verdict() == Verdict::Weaker) {
            out += &format!(
                "if each is meant:\n{}\n",
                command.lines().map(|l| format!("  {l}\n")).collect::<String>().trim_end()
            );
            out.extend(self.under_another_name().map(|command| format!("if it has another name now:\n  {command}\n")));
        }
        out
    }

    pub fn markdown(&self) -> String {
        let says = self.says();
        let mut out = format!("### {}{}\n", says[..1].to_uppercase(), &says[1..]);
        let red = self.red();
        out.extend(self.already_red().map(|line| format!("\n{line}\n")));
        if !red.is_empty() {
            out += "\n";
            out.extend(red.iter().map(|name| format!("- {}\n", code(name))));
        }
        let named = |all: &[(Named, String)]| -> String {
            let one = |(is, how): &(Named, String), more: Option<String>| {
                let more = more.map(|more| format!("; {more}")).unwrap_or_default();
                format!("- {} ({}): {}\n", code(&is.decl), is.kind, plain(&(how.replace('\n', "; ") + &more)))
            };
            alike(all, said).into_iter().map(|(x, others)| one(x, others)).collect()
        };
        let tighter = alike(&self.tighter, Weaker::said).into_iter().map(|(w, others)| {
            w.markdown("") + &others.map(|others| format!("  - {}\n", plain(&others))).unwrap_or_default()
        });
        for (title, of) in [
            (
                "Weaker than before",
                self.weaker.iter().map(|w| w.markdown(if w.word.is_some() { "[x] " } else { "[ ] " })).collect(),
            ),
            ("Not compared", named(&self.uncompared)),
            ("Refuses more", tighter.collect()),
            ("Answers otherwise", named(&self.answers)),
            ("Written otherwise, and no difference found", named(&self.same)),
        ] {
            if !of.is_empty() {
                out += &format!("\n**{title}**\n\n{of}");
            }
        }
        if let Some(command) = self.command() {
            out += &format!("\nIf each is meant, a commit says why:\n\n```sh\n{command}\n```\n");
            out.extend(
                self.under_another_name()
                    .map(|command| format!("\nIf it has another name now:\n\n```sh\n{command}\n```\n")),
            );
        }
        let also = self.also();
        if !also.is_empty() {
            let lines: String = also.iter().map(|line| format!("- {}\n", plain(line))).collect();
            out += &format!("\n<details><summary>Also in this change</summary>\n\n{lines}\n</details>\n");
        }
        let counts = self.tested.report.count(Status::Pass);
        out + &format!("\n<sub>spec-lang land, against {}; {counts} checks pass</sub>\n", code(&self.base))
    }

    pub fn reply(&self) -> Reply {
        let tested = self.suite.reply(&self.tested);
        let counts = tested.result.get("counts").cloned().unwrap_or(Json::Null);
        let stronger = |(is, how): &(Named, String)| is.json().set("how", how);
        let renamed = |[then, now]: &[String; 2]| Object::new().set("from", then).set("to", now);
        let weaker = |w: &Weaker| w.json().set("gone", w.gone).set("said", w.word.as_ref().map(Word::json));
        let taken = |g: &Guess| {
            let named = Object::new().set("from", &g.then).set("to", &g.now);
            named.set("only", g.is_only).set("command", written_down(g))
        };
        let unheld = |(is, why): &(Named, String)| is.json().set("why", why);
        let result = Object::new()
            .set("verdict", self.verdict().as_str())
            .set("says", self.says())
            .set("base", Object::new().set("name", &self.base).set("program", self.before.as_ref()))
            .set("weaker", self.weaker.iter().map(weaker).collect::<Json>())
            .set("stronger", self.stronger.iter().map(stronger).collect::<Json>())
            .set("renamed", self.renamed.iter().map(renamed).collect::<Json>())
            .set("taken", self.taken.iter().map(taken).collect::<Json>())
            .set("wider", self.wider.iter().map(stronger).collect::<Json>())
            .set("notCompared", self.uncompared.iter().map(unheld).collect::<Json>())
            .set("tighter", self.tighter.iter().map(Weaker::json).collect::<Json>())
            .set("answers", self.answers.iter().map(stronger).collect::<Json>())
            .set("same", self.same.iter().map(stronger).collect::<Json>())
            .set("unheard", self.unheard.iter().map(Word::json).collect::<Json>())
            .set("uncommitted", self.uncommitted.iter().map(shown).collect::<Vec<_>>())
            .set("counts", counts)
            .set("red", self.red())
            .set("redBefore", &self.red_before);
        Reply { verb: "land", ok: self.verdict() == Verdict::Lands, result, ..tested }
    }
}
