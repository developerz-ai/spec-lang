//! [`Asked`] as text and as JSON.

use super::{Asked, Hidden, Question, TOGETHER};
use crate::Loaded;
use crate::edit::Request;
use crate::pin::{line, said, written};
use crate::reply::{Diagnostics, Reply};
use spec_lang_mutate::Op;
use spec_lang_types::Checked;
use spec_lang_wire::{Json, Object};

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What of the text would have to be another, for the other answer.
fn changed(op: Op, was: &str, is: &str) -> String {
    let was = one_line(was);
    match op {
        Op::GuardGone | Op::StatementGone | Op::EdgeGone => format!("without `{was}`"),
        // The end of one note and the beginning of the next stand between them.
        Op::GuardOrder => format!("with the other of these first: `{}`", was.replace(") @guard(", "`, `")),
        _ => format!("with `{}` for `{was}`", one_line(is)),
    }
}

fn names(all: &[String]) -> String {
    all.iter().map(|name| format!("`{name}`")).collect::<Vec<_>>().join(", ")
}

impl Hidden {
    fn text(&self) -> String {
        let changed = changed(self.op, &self.was, &self.is);
        let after = if self.after.is_empty() { String::new() } else { format!(" after {}", names(&self.after)) };
        // What both answer alike shows in what they leave.
        let reads = if self.reads.is_empty() { "what it answers".into() } else { names(&self.reads) };
        format!(
            "-  {}: {}{after}\n   today  {}\n   else   {}, {changed}: {}\n   look   at {reads}; private: {}\n",
            self.about.as_str(),
            self.decl,
            self.today,
            self.otherwise,
            self.at,
            self.private.join(", "),
        )
    }

    fn json(&self) -> Object {
        let all = |names: &[String]| names.iter().map(String::as_str).collect::<Json>();
        Object::new()
            .set("about", self.about.as_str())
            .set("decl", &self.decl)
            .set("after", all(&self.after))
            .set("today", &self.today)
            .set("otherwise", &self.otherwise)
            .set("reads", all(&self.reads))
            .set("private", all(&self.private))
            .set("op", self.op.as_str())
            .set("at", &self.at)
            .set("was", &self.was)
            .set("is", &self.is)
    }
}

impl Question {
    fn text(&self, n: usize) -> String {
        let mut out = format!("{n}. {}: {}\n", self.about.as_str(), self.decl);
        for l in &self.lines {
            out += &format!("   {}{:<6} {}\n", "  ".repeat(l.depth), l.word.as_str(), l.text);
        }
        out += &format!("   today  {}. Is that right?\n", said(&self.today));
        out += &format!("   yes    {}", written(&self.yes, 12));
        out +=
            &format!("   no     {}, {}: {}\n", said(&self.otherwise), changed(self.op, &self.was, &self.is), self.at);
        out
    }

    fn json(&self) -> Object {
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
            (self.hidden.len(), "show with a private or a secret value, which is not shown"),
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
        let mut parts: Vec<String> = self.questions.iter().enumerate().map(|(i, q)| q.text(i + 1)).collect();
        if !self.hidden.is_empty() {
            let shown: String = self.hidden.iter().take(TOGETHER).map(Hidden::text).collect();
            let more = self.hidden.len().saturating_sub(TOGETHER);
            let more = if more == 0 { String::new() } else { format!("-  and {more} more: --json has all\n") };
            parts.push(format!(
                "No check says these either, and the check is yours to write: its values are private.\n{shown}{more}"
            ));
        }
        let none = if self.questions.is_empty() { "nothing to ask. " } else { "" };
        parts.push(format!("{none}{}\n", self.counted()));
        parts.join("\n")
    }

    pub fn reply(&self, loaded: &Loaded<Checked>) -> Reply {
        let result = Object::new()
            .set("questions", self.questions.iter().map(Question::json).collect::<Json>())
            .set("tried", self.tried)
            .set("waiting", self.waiting)
            .set("unnoticed", self.unnoticed)
            .set("alike", self.alike)
            .set("unsaid", self.unsaid)
            .set("hidden", self.hidden.iter().map(Hidden::json).collect::<Json>())
            .set("undecided", self.undecided);
        Reply::about(loaded, "ask", true, result, Diagnostics::default())
    }
}
