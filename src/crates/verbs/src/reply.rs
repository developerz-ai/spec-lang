//! What a verb says, in the one form of every verb: `src/README.md`, "The reply".

use crate::{Loaded, Stopped};
use spec_lang_diag::Diag;
use spec_lang_syntax::SourceMap;
use spec_lang_wire::{Json, Object};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq)]
pub struct Reply {
    pub verb: &'static str,
    /// The verb did what was asked, and found nothing wrong.
    pub ok: bool,
    /// The handle of the program it is about, `g:71c0...`; `None` when the texts are no program.
    pub program: Option<String>,
    /// What only this verb says.
    pub result: Object,
    pub diagnostics: Diagnostics,
}

impl Reply {
    /// One object, its keys always all there and in this order.
    pub fn json(self) -> Object {
        Object::new()
            .set("verb", self.verb)
            .set("ok", self.ok)
            .set("program", self.program)
            .set("result", self.result)
            .set("diagnostics", self.diagnostics.said.into_iter().collect::<Json>())
    }

    /// An answer about a program that loaded.
    pub fn about(loaded: &Loaded, verb: &'static str, ok: bool, result: Object, diagnostics: Diagnostics) -> Reply {
        Reply { verb, ok, program: Some(loaded.index().program().to_string()), result, diagnostics }
    }

    /// The verb's question has no answer in this program, and `why`.
    pub fn unanswered(loaded: &Loaded, verb: &'static str, why: &str) -> Reply {
        Reply::about(loaded, verb, false, Object::new().set("why", why), Diagnostics::default())
    }
}

impl Stopped {
    /// The answer of every verb to a program with errors.
    pub fn reply(&self, verb: &'static str) -> Reply {
        let result = Object::new().set("stage", self.stage().as_str());
        let diagnostics = Diagnostics::of(self.errors(), self.sources());
        match self {
            Stopped::Loading { .. } => Reply { verb, ok: false, program: None, result, diagnostics },
            Stopped::Checking { loaded, .. } => Reply::about(loaded, verb, false, result, diagnostics),
        }
    }
}

/// The diagnostics of one reply. The first of each code brings its lesson: forty equal errors teach it once.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Diagnostics {
    said: Vec<Object>,
    codes: BTreeSet<&'static str>,
}

impl Diagnostics {
    pub fn of(all: &[Diag], sources: &SourceMap) -> Self {
        let mut out = Diagnostics::default();
        for d in all {
            out.push(d, sources);
        }
        out
    }

    /// Add one, and give its place in the list.
    pub fn push(&mut self, d: &Diag, sources: &SourceMap) -> usize {
        let first = self.codes.insert(d.code);
        self.said.push(if first { d.clone().taught().json(sources) } else { d.json(sources) });
        self.said.len() - 1
    }
}
