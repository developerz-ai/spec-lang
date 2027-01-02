//! A [`Difference`] as text for a person, as Markdown for a pull request and as the result of a reply.

use super::{Compared, Difference, Named, Retold, Sides, Witness};
use crate::edit::Request;
use crate::pin::{line, said, written};
use crate::reply::{Diagnostics, Reply};
use spec_lang_wire::{Json, Object};

/// The names of a list that a line shows; the rest is counted.
const LISTED: usize = 6;

impl Witness {
    /// `refund(1, days: 31): ok -> fail Expired`.
    pub fn line(&self) -> String {
        let asks = match self.was.as_ref() {
            Some(was) => format!("{was}, as {}: ", self.asks),
            None if self.asks.is_empty() => String::new(),
            None => format!("{}: ", self.asks),
        };
        let gave = if self.old == self.new { self.new.clone() } else { format!("{} -> {}", self.old, self.new) };
        format!("{asks}{gave}")
    }

    /// Where it is asked and what else differs, a line each.
    pub fn details(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !self.given.is_empty() {
            out.push(format!("given {}", self.given.join(", ")));
        }
        if !self.after.is_empty() {
            out.push(format!("after {}", self.after.join("; ")));
        } else if self.drawn {
            let world: Vec<String> = self.world.iter().map(|(name, v)| format!("{name} = {v}")).collect();
            out.push(format!("where {}", world.join(", ")));
        }
        out.extend(self.now.iter().map(|now| format!("when it is {now}")));
        if !self.trace.is_empty() {
            out.push(format!("on the trace {}", self.trace.join("; ")));
        }
        out.extend(self.differs.iter().map(|(what, old, new)| format!("{what}: {old} -> {new}")));
        out
    }

    pub(crate) fn json(&self) -> Object {
        let pairs = |all: &[(String, String)]| all.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect::<Object>();
        let differs = |(what, old, new): &(String, String, String)| {
            Object::new().set("what", what).set("old", old).set("new", new)
        };
        let reached = if self.drawn { Json::from("not searched") } else { Json::from(&self.after) };
        Object::new()
            .set("asks", &self.asks)
            .set_opt("was", self.was.as_ref())
            .set("old", &self.old)
            .set("new", &self.new)
            .set_opt("given", some(&self.given))
            .set("start", Object::new().set("world", pairs(&self.world)).set("reached", reached))
            .set_opt("now", self.now.as_ref())
            .set_opt("trace", some(&self.trace))
            .set("differs", self.differs.iter().map(differs).collect::<Json>())
            .set_opt("story", self.story.as_ref().map(Retold::json))
    }
}

impl Retold {
    fn text(&self) -> String {
        let mut out = String::new();
        for l in &self.lines {
            out += &format!("      {}{:<6} {}\n", "  ".repeat(l.depth), l.word.as_str(), l.text);
        }
        out += &format!("      now    {}\n", said(&self.now));
        out.extend(self.was.iter().map(|was| format!("      before {}\n", said(was))));
        out.extend(self.test.iter().map(|test| format!("      test   {}", written(test, 15))));
        out
    }

    /// The story as a list, and its test to be opened.
    fn markdown(&self, decl: &str) -> String {
        let mut out = format!("\n**{}**\n\n", code(decl));
        for l in &self.lines {
            out += &format!("{}- {} {}\n", "  ".repeat(l.depth), l.word.as_str(), plain(&l.text));
        }
        out += &format!("- Now {}\n", plain(&said(&self.now)));
        out.extend(self.was.iter().map(|was| format!("- Before, {}\n", plain(&said(was)))));
        for e in self.test.iter().flat_map(|test| &test.edits) {
            let text = e.change.with().unwrap_or_default().trim_end();
            out += &format!("\n<details><summary>The test that says so, for {}</summary>\n\n", plain(&e.target));
            out += &format!("```slg\n{text}\n```\n\n</details>\n");
        }
        out
    }

    fn json(&self) -> Object {
        Object::new()
            .set("lines", self.lines.iter().map(line).collect::<Json>())
            .set("now", said(&self.now))
            .set_opt("was", self.was.as_ref().map(|was| said(was)))
            .set_opt("test", self.test.as_ref().map(Request::json))
    }
}

impl Named {
    pub(crate) fn json(&self) -> Object {
        Object::new().set("decl", &self.decl).set("kind", &self.kind).set("at", &self.at)
    }
}

impl Compared {
    /// What was tried where no difference is shown.
    pub(crate) fn tried(&self) -> String {
        match (&self.why, self.runs, self.silent) {
            (Some(why), 0, _) => format!("not compared: {why}"),
            (Some(why), runs, silent) if silent >= runs => format!("not compared in {runs} runs: {why}"),
            (Some(why), runs, silent) => {
                format!("no difference found in {} runs; {silent} more said nothing: {why}", runs - silent)
            }
            (None, 1, _) => "no difference found".into(),
            (None, runs, _) => format!("no difference found in {runs} runs"),
        }
    }

    fn json(&self) -> Object {
        self.is
            .json()
            .set_opt("through", some(&self.through))
            .set_opt("shape", some(&self.shape))
            .set("witnesses", self.witnesses.iter().map(Witness::json).collect::<Json>())
            .set("runs", self.runs)
            .set_opt("silent", (self.silent > 0).then_some(self.silent))
            .set_opt("why", self.why.as_ref())
    }

    fn text(&self) -> String {
        let through =
            if self.through.is_empty() { String::new() } else { format!(", through {}", listed(&self.through)) };
        let mut out = format!("  {}  {}{through}  {}\n", self.is.decl, self.is.kind, self.is.at);
        out.extend(self.shape.iter().map(|s| format!("    {s}\n")));
        for w in &self.witnesses {
            out += &format!("    {}\n", w.line());
            out.extend(w.details().iter().map(|line| format!("      {line}\n")));
            out.extend(w.story.iter().map(Retold::text));
        }
        if self.witnesses.is_empty() {
            out += &format!("    {}\n", self.tried());
        }
        out
    }
}

/// The first names, and how many more.
fn listed(names: &[String]) -> String {
    let more = names.len().saturating_sub(LISTED);
    let first = names[..names.len() - more].join(", ");
    if more == 0 { first } else { format!("{first} and {more} more") }
}

impl Difference {
    /// Nothing is written differently.
    pub fn is_empty(&self) -> bool {
        self.changed.is_empty() && self.renamed.is_empty() && self.new.is_empty() && self.gone.is_empty()
    }

    /// How hard whole programs were looked at, and how many leaned on a change without a sign of it.
    fn looked(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !self.leaning.is_empty() {
            let those = if self.leaning.len() == 1 {
                "1 other leans".into()
            } else {
                format!("{} others lean", self.leaning.len())
            };
            out.push(format!("{those} on a change: no difference found"));
        }
        let (traces, steps) = self.traces;
        if traces > 0 {
            out.push(format!("whole programs: {traces} traces of up to {steps} calls on both, seed {}", self.seed));
        }
        if let Some(untold) = self.untold.filter(|n| *n > 0) {
            out.push(format!(
                "{untold} shown without a story: no test is written for it, or only with a private or a secret value"
            ));
        }
        out
    }

    pub fn text(&self, sides: &Sides) -> String {
        let mut out = String::new();
        for (what, name, loaded) in
            [("old", &sides.names[0], &sides.loaded[0]), ("new", &sides.names[1], &sides.loaded[1])]
        {
            out += &format!("{what}  {}  {name}\n", loaded.index().program());
        }
        if self.is_empty() {
            return out + "nothing is written differently\n";
        }
        for (title, all) in [("changed", &self.changed), ("the same, and what they lean on changed", &self.through)] {
            if !all.is_empty() {
                out += &format!("\n{title}\n{}", all.iter().map(Compared::text).collect::<String>());
            }
        }
        if !self.renamed.is_empty() {
            let each = self.renamed.iter().map(|(from, to)| format!("  {from} -> {to}\n"));
            out += &format!("\nonly renamed or moved\n{}", each.collect::<String>());
        }
        for (title, all) in [("new", &self.new), ("gone", &self.gone)] {
            if !all.is_empty() {
                let each = all.iter().map(|n| format!("  {}  {}  {}\n", n.decl, n.kind, n.at));
                out += &format!("\n{title}\n{}", each.collect::<String>());
            }
        }
        let looked = self.looked();
        out + if looked.is_empty() { "" } else { "\n" } + &looked.iter().map(|l| format!("{l}\n")).collect::<String>()
    }

    /// A comment for whoever reviews: what is different first, everything else a line.
    pub fn markdown(&self, sides: &Sides) -> String {
        let told = || self.changed.iter().chain(&self.through).filter(|c| !c.witnesses.is_empty());
        let mut out = "### What this change does\n\n".to_string();
        if self.is_empty() {
            return out + "Nothing is written differently.\n";
        }
        if told().next().is_some() {
            out += "| | Asked | Before | Now |\n|---|---|---|---|\n";
        }
        for c in told() {
            for (i, w) in c.witnesses.iter().enumerate() {
                let who = if i == 0 { code(&c.is.decl) } else { String::new() };
                let because = |x: &Compared| format!("<br>through {}", code(&listed(&x.through)));
                let who = if i == 0 && !c.through.is_empty() { who + &because(c) } else { who };
                let mut asked = if w.asks.is_empty() { String::new() } else { code(&w.asks) };
                let place = Witness { differs: Vec::new(), ..w.clone() }.details();
                asked.extend(place.iter().map(|line| format!("<br>{}", first_word_plain(line))));
                let side = |gave: &str, of: fn(&(String, String, String)) -> &String| {
                    let also = w.differs.iter().map(|d| format!("<br>{}", code(&format!("{} = {}", d.0, of(d)))));
                    code(gave) + &also.collect::<String>()
                };
                out += &format!("| {who} | {asked} | {} | {} |\n", side(&w.old, |d| &d.1), side(&w.new, |d| &d.2));
            }
        }
        let mut lines = Vec::new();
        for c in self.changed.iter().chain(&self.through) {
            lines.extend((!c.shape.is_empty()).then(|| format!("{}: {}", code(&c.is.decl), c.shape.join("; "))));
        }
        let silent = self.changed.iter().filter(|c| c.witnesses.is_empty());
        lines.extend(silent.map(|c| format!("{} {}: {}", c.is.kind, code(&c.is.decl), c.tried())));
        lines.extend(self.renamed.iter().map(|(from, to)| format!("{} is {} now", code(from), code(to))));
        for (title, all) in [("New", &self.new), ("Gone", &self.gone)] {
            if !all.is_empty() {
                let names = all.iter().map(|n| format!("{} {}", n.kind, code(&n.decl))).collect::<Vec<_>>();
                lines.push(format!("{title}: {}", names.join(", ")));
            }
        }
        lines.extend(self.looked());
        for c in told() {
            out.extend(c.witnesses.iter().filter_map(|w| Some(w.story.as_ref()?.markdown(&c.is.decl))));
        }
        out += if told().next().is_some() { "\n" } else { "" };
        out += &lines.iter().map(|line| format!("- {line}\n")).collect::<String>();
        out + &format!("\n<sub>spec-lang diff, {} against {}</sub>\n", code(&sides.names[1]), code(&sides.names[0]))
    }

    pub fn reply(&self, sides: &Sides) -> Reply {
        let side = |i: usize| {
            Object::new().set("name", &sides.names[i]).set("program", sides.loaded[i].index().program().to_string())
        };
        let moved = |(from, to): &(String, String)| Object::new().set("from", from).set("to", to);
        let looked = Object::new().set("traces", self.traces.0).set("steps", self.traces.1).set("seed", self.seed);
        let result = Object::new()
            .set("old", side(0))
            .set("new", side(1))
            .set("changed", self.changed.iter().map(Compared::json).collect::<Json>())
            .set("through", self.through.iter().map(Compared::json).collect::<Json>())
            .set("leaning", self.leaning.len())
            .set("renamed", self.renamed.iter().map(moved).collect::<Json>())
            .set("added", self.new.iter().map(Named::json).collect::<Json>())
            .set("gone", self.gone.iter().map(Named::json).collect::<Json>())
            .set("whole", looked)
            .set_opt("untold", self.untold);
        Reply::about(&sides.loaded[1], "diff", true, result, Diagnostics::default())
    }
}

/// A list, where it has something in it.
fn some(all: &Vec<String>) -> Option<Json> {
    (!all.is_empty()).then(|| Json::from(all))
}

/// A piece of source inside a line or a cell of a table.
pub(crate) fn code(text: &str) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ").replace('|', "\\|");
    if text.contains('`') { format!("`` {text} ``") } else { format!("`{text}`") }
}

/// Words of a program as text, whatever Markdown or HTML they would be.
pub(crate) fn plain(text: &str) -> String {
    let quoted = text.split('`').enumerate().map(|(i, part)| {
        // Every other part stands between two ticks, and there nothing means anything.
        if i % 2 == 1 { part.to_string() } else { escaped(part) }
    });
    quoted.collect::<Vec<_>>().join("`")
}

fn escaped(text: &str) -> String {
    let one = |c: char| if "\\*_[]<>&#|~".contains(c) { format!("\\{c}") } else { c.to_string() };
    text.chars().map(one).collect()
}

/// `after`, `where` or `on the trace` as words, what follows as source.
fn first_word_plain(line: &str) -> String {
    let word = ["on the trace ", "after ", "where "].into_iter().find(|w| line.starts_with(w)).unwrap_or_default();
    format!("{word}{}", code(&line[word.len()..]))
}
