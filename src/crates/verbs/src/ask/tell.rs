//! [`Asked`] as text and as JSON.

use super::{Asked, Question};
use crate::Loaded;
use crate::edit::{Change, Edit, Request};
use crate::reply::{Diagnostics, Reply};
use spec_lang_mutate::Op;
use spec_lang_types::Checked;
use spec_lang_wire::{Json, Object};

/// Where nothing is refused and nothing comes back.
const DONE: &str = "it goes through";

fn said(then: &[String]) -> String {
    if then.is_empty() { DONE.to_string() } else { then.join(", and ") }
}

/// The text an edit brings, below where it goes.
fn written(r: &Request) -> String {
    let of = |e: &Edit| {
        let text: String = e.change.with().unwrap_or_default().lines().map(|l| format!("            {l}\n")).collect();
        let what = if let Change::Add { place: Some(_), .. } = e.change { "add to the `@cases` of" } else { "add to" };
        format!("{what} {}\n{text}", e.target)
    };
    r.edits.iter().map(of).collect()
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Question {
    /// What of the text would have to be another, for the other answer.
    fn changed(&self) -> String {
        let was = one_line(&self.was);
        match self.op {
            Op::GuardGone | Op::StatementGone | Op::EdgeGone => format!("without `{was}`"),
            // The end of one note and the beginning of the next stand between them.
            Op::GuardOrder => format!("with the other of these first: `{}`", was.replace(") @guard(", "`, `")),
            _ => format!("with `{}` for `{was}`", one_line(&self.is)),
        }
    }

    fn text(&self, n: usize) -> String {
        let mut out = format!("{n}. {}: {}\n", self.about.as_str(), self.decl);
        for l in &self.lines {
            out += &format!("   {}{:<6} {}\n", "  ".repeat(l.depth), l.word.as_str(), l.text);
        }
        out += &format!("   today  {}. Is that right?\n", said(&self.today));
        out += &format!("   yes    {}", written(&self.yes));
        out += &format!("   no     {}, {}: {}\n", said(&self.otherwise), self.changed(), self.at);
        out
    }

    fn json(&self) -> Object {
        let line = |l: &crate::story::Line| {
            Object::new().set("depth", l.depth).set("word", l.word.as_str()).set("text", &l.text)
        };
        Object::new()
            .set("about", self.about.as_str())
            .set("decl", &self.decl)
            .set("lines", self.lines.iter().map(line).collect::<Json>())
            .set("today", said(&self.today))
            .set("otherwise", said(&self.otherwise))
            .set("op", self.op.as_str())
            .set("at", &self.at)
            .set("was", &self.was)
            .set("is", &self.is)
            .set("yes", self.yes.json())
            .set("no", self.no.json())
            .set_opt("mend", self.mend.as_ref().map(Request::json))
            .set("settles", self.settles)
    }
}

impl Asked {
    /// How the questions came about, in one line.
    fn counted(&self) -> String {
        let (tried, asked) = (self.tried, self.questions.len());
        let questions = if asked == 1 { "question" } else { "questions" };
        let mut out =
            format!("{tried} small changes tried, {} that no check notices: {asked} {questions}", self.unnoticed);
        for (n, what) in [
            (self.alike, "answer alike as far as was looked"),
            (self.unsaid, "show in no way a test can say"),
            (self.hidden, "show with a private or a secret value, which is not shown"),
            (self.undecided, "took too many steps to tell"),
            (self.waiting, "wait until these are answered"),
        ] {
            if n > 0 {
                out += &format!(", {n} {what}");
            }
        }
        out
    }

    pub fn text(&self) -> String {
        if self.questions.is_empty() {
            return format!("nothing to ask. {}\n", self.counted());
        }
        let each: Vec<String> = self.questions.iter().enumerate().map(|(i, q)| q.text(i + 1)).collect();
        format!("{}\n{}\n", each.join("\n"), self.counted())
    }

    pub fn reply(&self, loaded: &Loaded<Checked>) -> Reply {
        let result = Object::new()
            .set("questions", self.questions.iter().map(Question::json).collect::<Json>())
            .set("tried", self.tried)
            .set("waiting", self.waiting)
            .set("unnoticed", self.unnoticed)
            .set("alike", self.alike)
            .set("unsaid", self.unsaid)
            .set("hidden", self.hidden)
            .set("undecided", self.undecided);
        Reply::about(loaded, "ask", true, result, Diagnostics::default())
    }
}
