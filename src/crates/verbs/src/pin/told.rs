//! A check that somebody could write, run in the program that is to pass it: whatever is said of it was there.

use super::Pinned;
use crate::edit::{Change, Edit, Request, propose};
use crate::story::{Line, Word, story};
use crate::{Overlay, Project};
use spec_lang_cache::Store;
use spec_lang_ir::Program;
use spec_lang_testing::{Config, Runner, Status};
use spec_lang_wire::Object;
use std::collections::BTreeSet;

/// Who runs such checks in one program.
pub(crate) struct Teller<'a> {
    pub(crate) project: &'a Project,
    pub(crate) program: &'a Program,
    pub(crate) config: Config,
    pub(crate) store: &'a Store,
}

/// The story of a check that passes.
pub(crate) struct Told {
    /// What leads there: given, where and when.
    pub(crate) lines: Vec<Line>,
    /// What comes of it.
    pub(crate) then: Vec<String>,
}

/// Why there is none.
pub(crate) enum NotTold {
    NoProgram,
    Red,
}

impl Teller<'_> {
    /// A name that no declaration of the program and none of `others` has.
    pub(crate) fn free(&self, name: &str, others: &BTreeSet<String>) -> String {
        let p = self.program;
        let is_taken = |name: &str| others.contains(name) || p.own().any(|d| p.info(d).name == name);
        let numbered = (2..).map(|n| format!("{name}_{n}"));
        std::iter::once(name.to_string()).chain(numbered).find(|name| !is_taken(name)).unwrap_or_default()
    }

    /// The story of `pinned` in the program with `unwritten`.
    pub(crate) fn told(&self, unwritten: &Overlay, pinned: &Pinned) -> Result<Told, NotTold> {
        let name = self.free(pinned.name(), &BTreeSet::new());
        let there = propose(self.project, unwritten, &only(pinned.edit(&name))).map_err(|_| NotTold::NoProgram)?;
        let there = self.project.check_known(&there.edits, self.store).map_err(|_| NotTold::NoProgram)?;
        let check = pinned.check(&there.program.prog, &name).ok_or(NotTold::NoProgram)?;
        let judged = Runner::new(&there.program, self.config).check(check);
        if judged.check.status != Status::Pass {
            return Err(NotTold::Red);
        }
        let mut lines = story(&there.program, check, &judged, self.config).lines;
        let from = lines.iter().rposition(|l| l.word != Word::Then).map_or(0, |i| i + 1);
        let then = lines.split_off(from).into_iter().map(|l| l.text).collect();
        Ok(Told { lines, then })
    }
}

pub(crate) fn only(edit: Edit) -> Request {
    Request { edits: vec![edit], ..Request::default() }
}

/// Where nothing is refused and nothing comes back.
const DONE: &str = "it goes through";

pub(crate) fn said(then: &[String]) -> String {
    if then.is_empty() { DONE.to_string() } else { then.join(", and ") }
}

/// The text an edit brings, below where it goes and so far to the right.
pub(crate) fn written(r: &Request, indent: usize) -> String {
    let of = |e: &Edit| {
        let text: String =
            e.change.with().unwrap_or_default().lines().map(|l| format!("{:indent$}{l}\n", "")).collect();
        let what = if let Change::Add { place: Some(_), .. } = e.change { "add to the `@cases` of" } else { "add to" };
        format!("{what} {}\n{text}", e.target)
    };
    r.edits.iter().map(of).collect()
}

pub(crate) fn line(l: &Line) -> Object {
    Object::new().set("depth", l.depth).set("word", l.word.as_str()).set("text", &l.text)
}
