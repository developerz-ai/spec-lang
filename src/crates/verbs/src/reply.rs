//! What a verb says, in the one form of every verb: `src/README.md`, "The reply".

use crate::{Loaded, Stopped};
use spec_lang_diag::Diag;
use spec_lang_ir::Program;
use spec_lang_syntax::SourceMap;
use spec_lang_wire::{Json, Object};
use std::borrow::Borrow;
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
    pub fn about(
        loaded: &Loaded<impl Borrow<Program>>,
        verb: &'static str,
        ok: bool,
        result: Object,
        diagnostics: Diagnostics,
    ) -> Reply {
        Reply { verb, ok, program: Some(loaded.index().program().to_string()), result, diagnostics }
    }

    /// The same with one more thing said, or another value for one.
    pub(crate) fn with(self, key: &str, value: impl Into<Json>) -> Reply {
        Reply { result: self.result.set(key, value), ..self }
    }

    /// The verb's question has no answer in this program, and `why`.
    pub fn unanswered(loaded: &Loaded<impl Borrow<Program>>, verb: &'static str, why: &str) -> Reply {
        Reply::about(loaded, verb, false, Object::new().set("why", why), Diagnostics::default())
    }
}

impl Reply {
    /// The verb's question names no program, and `why`.
    pub fn none(verb: &'static str, why: &str) -> Reply {
        let result = Object::new().set("why", why);
        Reply { verb, ok: false, program: None, result, diagnostics: Diagnostics::default() }
    }

    /// The verb had its answer, and the files could not take it.
    pub fn lost(verb: &'static str, why: &Diag) -> Reply {
        let result = Object::new().set("written", false);
        Reply {
            verb,
            ok: false,
            program: None,
            result,
            diagnostics: Diagnostics::of(std::slice::from_ref(why), &SourceMap::new()),
        }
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
    /// Those that a later one may say again, by their places.
    causes: Vec<(Diag, usize)>,
}

impl Diagnostics {
    pub fn of(all: &[Diag], sources: &SourceMap) -> Self {
        let mut out = Diagnostics::default();
        for d in all {
            out.push(d, sources);
        }
        out
    }

    /// Take out the lessons somebody has, and note those they get now.
    pub(crate) fn teach_once(&mut self, taught: &mut BTreeSet<String>) {
        for d in &mut self.said {
            let code = d.get("code").and_then(Json::as_str).unwrap_or_default().to_string();
            if d.get("lesson").is_some() && !taught.insert(code) {
                *d = d.iter().filter(|(key, _)| *key != "lesson").map(|(key, v)| (key, v.clone())).collect();
            }
        }
    }

    /// Add what `check` ended with, and give its place in the list. One that is there already for the same cause gets
    /// the check's name among its `related` instead.
    pub fn of_check(&mut self, check: &str, d: &Diag, sources: &SourceMap) -> usize {
        let there = self.causes.iter().find(|(earlier, _)| d.has_the_cause_of(earlier)).map(|(_, i)| *i);
        if let Some((i, said)) = there.and_then(|i| Some((i, self.said.get_mut(i)?))) {
            let mut related = said.get("related").and_then(Json::as_arr).unwrap_or_default().to_vec();
            related.push(check.into());
            *said = std::mem::take(said).set("related", related);
            return i;
        }
        let i = self.push(d, sources);
        self.causes.push((d.clone(), i));
        i
    }

    /// Add one, and give its place in the list.
    pub fn push(&mut self, d: &Diag, sources: &SourceMap) -> usize {
        let first = self.codes.insert(d.code);
        self.said.push(if first { d.clone().taught().json(sources) } else { d.json(sources) });
        self.said.len() - 1
    }
}
