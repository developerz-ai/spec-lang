//! A [`Landing`] as text for a person, as Markdown for a pull request and as the result of a reply.

use super::word::TRAILER;
use super::{Landing, Verdict, Weaker, Word};
use crate::diff::{Turn, Witness, code, plain};
use crate::reply::Reply;
use spec_lang_testing::Status;
use spec_lang_wire::{Json, Object};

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

impl Weaker {
    fn text(&self) -> String {
        let mut out = format!("  {}  {}  {}", self.is.decl, self.is.kind, self.is.at).trim_end().to_string() + "\n";
        out.extend(self.what.iter().map(|what| format!("    {what}\n")));
        for w in &self.shown {
            out += &format!("    {}: {}\n", turned(w), w.line());
            out.extend(w.details().iter().map(|line| format!("      {line}\n")));
        }
        out.extend(self.looked.iter().map(|looked| format!("    {looked}\n")));
        out.extend(self.word.iter().map(|word| format!("    said in {}: {}\n", word.commit, word.why)));
        out
    }

    fn markdown(&self) -> String {
        let is_said = if self.word.is_some() { "x" } else { " " };
        let mut out = format!("- [{is_said}] **{}** ({})\n", code(&self.is.decl), self.is.kind);
        out.extend(self.what.iter().map(|what| format!("  - {}\n", plain(what))));
        for w in &self.shown {
            let mut place = w.clone();
            place.differs.clear();
            let place = place.details();
            let place = place.iter().map(|line| format!(", {}", plain(line))).collect::<String>();
            out += &format!("  - {}: {}{place}\n", turned(w), code(&w.line()));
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
            .set("gone", self.gone)
            .set("what", &self.what)
            .set_opt("passesNow", turned(Turn::LetsIn))
            .set_opt("refusedNow", turned(Turn::ShutsOut))
            .set_opt("looked", self.looked.as_ref())
            .set("said", self.word.as_ref().map(Word::json))
    }
}

impl Word {
    fn json(&self) -> Object {
        Object::new().set("commit", &self.commit).set("of", &self.of).set("why", &self.why)
    }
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

    /// The verdict in a line.
    fn says(&self) -> String {
        match (self.verdict(), self.weaker.len()) {
            (Verdict::Red, _) => format!("does not land: {} red", are(self.red().len())),
            (Verdict::Weaker, _) => {
                format!("does not land yet: {} weaker, and no commit says why", are(self.unsaid().len()))
            }
            (Verdict::Lands, 0) => "lands: the checks pass, and nothing was found weaker".into(),
            (Verdict::Lands, n) => format!("lands: the checks pass, and of what is weaker a commit says why ({n})"),
        }
    }

    /// The command that says what nobody has said, to be filled in.
    fn command(&self) -> Option<String> {
        let unsaid = self.unsaid();
        let trailer = |w: &&Weaker| format!(" \\\n  --trailer '{TRAILER}: {}: <why>'", w.is.decl);
        (!unsaid.is_empty())
            .then(|| format!("git commit --allow-empty -m 'Say why'{}", unsaid.iter().map(trailer).collect::<String>()))
    }

    /// What is neither red nor weaker, a line each.
    fn also(&self) -> Vec<String> {
        let mut out: Vec<String> =
            self.stronger.iter().map(|(is, how)| format!("{} {}: {how}", is.kind, is.decl)).collect();
        if self.answers > 0 {
            let who =
                if self.answers == 1 { "1 other answers".into() } else { format!("{} others answer", self.answers) };
            out.push(format!("{who} otherwise, and no weaker for it: `spec-lang diff` shows what"));
        }
        out.extend(self.unheard.iter().map(|word| match word.why.is_empty() {
            true => format!("commit {} says no reason for `{}`", word.commit, word.of),
            false => format!("commit {} says why `{}` is weaker, and nothing of that name is", word.commit, word.of),
        }));
        out
    }

    pub fn text(&self) -> String {
        let mut out = format!("against {}\n", self.base);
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
        for (title, said) in [("weaker, and no commit says why", false), ("weaker, and said to be", true)] {
            let of: String = self.weaker.iter().filter(|w| w.word.is_some() == said).map(Weaker::text).collect();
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
        }
        out
    }

    pub fn markdown(&self) -> String {
        let says = self.says();
        let mut out = format!("### {}{}\n", says[..1].to_uppercase(), &says[1..]);
        let red = self.red();
        if !red.is_empty() {
            out += "\n";
            out.extend(red.iter().map(|name| format!("- {}\n", code(name))));
        }
        if !self.weaker.is_empty() {
            out += "\n**Weaker than before**\n\n";
            out.extend(self.weaker.iter().map(Weaker::markdown));
        }
        if let Some(command) = self.command() {
            out += &format!("\nIf each is meant, a commit says why:\n\n```sh\n{command}\n```\n");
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
        let stronger = |(is, how): &(crate::diff::Named, String)| is.json().set("how", how);
        let result = Object::new()
            .set("verdict", self.verdict().as_str())
            .set("base", Object::new().set("name", &self.base).set("program", self.before.as_ref()))
            .set("weaker", self.weaker.iter().map(Weaker::json).collect::<Json>())
            .set("stronger", self.stronger.iter().map(stronger).collect::<Json>())
            .set("answers", self.answers)
            .set("unheard", self.unheard.iter().map(Word::json).collect::<Json>())
            .set("counts", counts)
            .set("red", self.red());
        Reply { verb: "land", ok: self.verdict() == Verdict::Lands, result, ..tested }
    }
}
