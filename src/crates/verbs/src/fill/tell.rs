//! [`Filled`] as text and as JSON.

use super::{Candidate, Choice, Filled, Missing, Question};
use crate::Loaded;
use crate::edit::Request;
use crate::pin::{line, written};
use crate::reply::{Diagnostics, Reply};
use spec_lang_fill::Ended;
use spec_lang_testing::Evidence;
use spec_lang_types::Checked;
use spec_lang_wire::{Json, Object};
use std::collections::BTreeMap;

fn count(n: usize, one: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") }
}

/// `n` with a mark at every third digit.
fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let marked = digits.chars().enumerate().flat_map(|(i, c)| {
        let behind = digits.len() - i;
        (i > 0 && behind.is_multiple_of(3)).then_some(',').into_iter().chain([c])
    });
    marked.collect()
}

/// `1, 3 and 4` for places that count from 0.
fn places(of: &[usize]) -> String {
    let names: Vec<String> = of.iter().map(|i| (i + 1).to_string()).collect();
    match names.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, first)) => format!("{} and {last}", first.join(", ")),
        None => String::new(),
    }
}

impl Candidate {
    /// `4 checks pass: 3 example, 1 sampled(100)`.
    pub fn passed(&self) -> String {
        if self.checks.is_empty() {
            return "no check looks at it: nothing says that it is right".into();
        }
        let mut by: BTreeMap<String, usize> = BTreeMap::new();
        for (_, evidence) in &self.checks {
            *by.entry(evidence.to_string()).or_default() += 1;
        }
        let each: Vec<String> = by.iter().map(|(evidence, n)| format!("{n} {evidence}")).collect();
        let pass = if self.checks.len() == 1 { "passes" } else { "pass" };
        format!("{} {pass}: {}", count(self.checks.len(), "check"), each.join(", "))
    }

    fn text(&self, n: usize) -> String {
        let body = self.body.replace('\n', "\n   ");
        let special = if self.special { "\n   it has a value in it that only an example names" } else { "" };
        format!("{n}. {body}\n   {}{special}\n", self.passed())
    }

    fn json(&self) -> Object {
        let check = |(name, evidence): &(String, Evidence)| {
            Object::new().set("check", name).set("evidence", evidence.to_string())
        };
        Object::new()
            .set("body", &self.body)
            .set("passed", self.passed())
            .set("special", self.special)
            .set("checks", self.checks.iter().map(check).collect::<Json>())
            .set("edit", self.edit.json())
    }
}

impl Question {
    fn text(&self) -> String {
        let mut out = format!("what is meant? {}\n", self.decl);
        for l in &self.lines {
            out += &format!("   {}{:<6} {}\n", "  ".repeat(l.depth), l.word.as_str(), l.text);
        }
        out.extend(self.choices.iter().map(Choice::text));
        out
    }

    fn json(&self) -> Object {
        Object::new()
            .set("decl", &self.decl)
            .set("lines", self.lines.iter().map(line).collect::<Json>())
            .set("choices", self.choices.iter().map(Choice::json).collect::<Json>())
    }
}

impl Choice {
    /// The row or the test as it is pasted.
    pub fn row(&self) -> String {
        written(&self.check, 0).trim().to_string()
    }

    fn text(&self) -> String {
        format!("   {}: that is {}; {}", self.then, places(&self.bodies), written(&self.check, 12))
    }

    fn json(&self) -> Object {
        Object::new()
            .set("then", &self.then)
            .set("bodies", self.bodies.iter().map(|i| i + 1).collect::<Vec<_>>())
            .set("check", self.check.json())
    }
}

impl Filled {
    fn how_far(&self) -> String {
        let l = &self.looked;
        let (why, far) = match l.ended {
            Ended::Enough => ("", format!("every body of up to {} was looked at", count(l.whole.into(), "word"))),
            Ended::Budget => (
                "the budget is spent: ",
                format!("every body of up to {} was looked at", count(l.whole.into(), "word")),
            ),
            Ended::Refused => (
                "enough passed the rows and not the other checks, so another row would help: ",
                format!("every body of up to {} was looked at", count(l.whole.into(), "word")),
            ),
            Ended::Closed => ("", "every body there is was looked at".to_string()),
        };
        let mut out =
            format!("{why}{far}, {} that give something else, in {} steps", grouped(l.terms as u64), grouped(l.steps),);
        if self.alike > 0 {
            let pass = if self.alike == 1 { "passes and answers" } else { "pass and answer" };
            out += &format!("; {} more {pass} like one of these as far as was looked", self.alike);
        }
        out + "\n"
    }

    /// What came of it in a line, for a place with no room for more.
    pub fn summary(&self) -> String {
        match (self.bodies.len(), self.questions.is_empty()) {
            (0, _) => format!("nothing found for {}: {}", self.hole.hole, self.nothing().replace('\n', " ").trim_end()),
            (1, _) => format!("one body for {}", self.hole.hole),
            (n, true) => format!("{n} bodies for {}", self.hole.hole),
            (n, false) => format!("{n} bodies for {}, which do not do the same: what is meant?", self.hole.hole),
        }
    }

    pub fn text(&self) -> String {
        let mut out = self.hole.text() + "\n";
        if self.bodies.is_empty() {
            out += &self.nothing();
            return out + &self.how_far();
        }
        out.extend(self.bodies.iter().enumerate().map(|(i, c)| c.text(i + 1)));
        out.extend(self.questions.iter().map(|q| format!("\n{}", q.text())));
        out += &format!("\n{}", self.how_far());
        out + &format!("to take one: spec-lang fill {} --write 1\n", self.hole.name)
    }

    /// Why there is no body, and which came nearest.
    fn nothing(&self) -> String {
        let Some(near) = &self.nearest else {
            return "nothing found: no check comes to it, so nothing says what is meant. Write a case.\n".into();
        };
        let mut out = "nothing found that passes.\n".to_string();
        if let (0, Some(check)) = (near.of, &near.fails) {
            out += &format!(
                "nearest: {}\n   passes every example, and not {check} with all of its samples\n",
                near.body.text
            );
        }
        if near.of > 0 {
            out += &format!("nearest: {}\n   passes {} of {}", near.body.text, near.passes, count(near.of, "example"));
            out += &near.fails.as_ref().map_or("\n".into(), |fails| format!(", and not {fails}\n"));
        }
        out
    }

    pub fn reply(&self, loaded: &Loaded<Checked>, written: Option<usize>) -> Reply {
        let l = &self.looked;
        let looked = Object::new()
            .set("words", u32::from(l.whole))
            .set("terms", l.terms)
            .set("steps", l.steps)
            .set("budget", l.most)
            .set("ended", ended(l.ended));
        let nearest = self.nearest.as_ref().map(|n| {
            Object::new()
                .set("body", &n.body.text)
                .set("passes", n.passes)
                .set("of", n.of)
                .set_opt("fails", n.fails.as_ref())
        });
        let result = Object::new()
            .set("hole", self.hole.json())
            .set("bodies", self.bodies.iter().map(Candidate::json).collect::<Json>())
            .set("questions", self.questions.iter().map(Question::json).collect::<Json>())
            .set("alike", self.alike)
            .set("looked", looked)
            .set_opt("nearest", nearest)
            .set_opt("written", written);
        Reply::about(loaded, "fill", !self.bodies.is_empty(), result, Diagnostics::default())
    }
}

fn ended(why: Ended) -> &'static str {
    match why {
        Ended::Enough => "enough",
        Ended::Budget => "budget",
        Ended::Refused => "refused",
        Ended::Closed => "all",
    }
}

/// The holes of a program, for whoever did not say which.
pub fn listed(all: &[Missing]) -> String {
    if all.is_empty() {
        return "no hole: write `?name` where a body or a value is missing\n".into();
    }
    all.iter().map(|m| format!("{}   {}\n", m.text(), count(m.checks, "check"))).collect()
}

pub fn reply_of(loaded: &Loaded<Checked>, all: &[Missing]) -> Reply {
    let result = Object::new().set("holes", all.iter().map(Missing::json).collect::<Json>());
    Reply::about(loaded, "fill", true, result, Diagnostics::default())
}

impl Filled {
    /// What puts body `n` there, counted from 1.
    pub fn chosen(&self, n: usize) -> Result<&Request, String> {
        let there = self.bodies.len();
        let chosen = n.checked_sub(1).and_then(|i| self.bodies.get(i));
        chosen.map(|c| &c.edit).ok_or_else(|| match there {
            0 => "no body was found, so there is none to write".into(),
            1 => format!("there is no body {n}: one was found"),
            _ => format!("there is no body {n}: they are 1 to {there}"),
        })
    }
}
