//! The run as somebody reads it who looks for a mistake: each call with its arguments and its reply, and what each
//! statement in it bound, wrote or decided.

use super::Interp;
use crate::display::show;
use crate::error::{Halt, Halted};
use crate::eval::{Env, Flow};
use crate::value::Value;
use crate::watch::Log;
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use std::cell::RefCell;

impl Interp<'_> {
    fn log(&self) -> Option<&RefCell<Log>> {
        self.watch.as_ref()?.log.as_ref()
    }

    pub(crate) fn source(&self, at: Span) -> String {
        self.prog.snippet(at).split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// The body of `decl` is about to run, with these arguments.
    pub(super) fn enters(&self, decl: &DeclInfo, params: &[Param], env: &Env) {
        if let Some(log) = self.log() {
            let told = |name: Name, v| match params.iter().find(|p| p.name == name) {
                Some(p) => self.told(p.span, v),
                None => show(self.prog, v),
            };
            let given = env.named().map(|(name, v)| format!("{name}: {}", told(name, v)));
            let given = given.collect::<Vec<_>>().join(", ");
            let mut log = log.borrow_mut();
            log.line(format!("{}({given})", self.prog.qualified(decl)));
            log.depth += 1;
        }
    }

    /// It ran.
    pub(super) fn leaves(&self, decl: &DeclInfo, gave: &Halted<Value>) {
        if let Some(log) = self.log() {
            let mut log = log.borrow_mut();
            log.line(match gave {
                Ok(v) => format!("= {}", self.told(decl.name_span, v)),
                Err(Halt::Fail(f)) => format!("= {}", show(self.prog, &Value::Failure(f.clone()))),
                Err(_) => "stops here".into(),
            });
            log.depth = log.depth.saturating_sub(1);
        }
    }

    /// A choice was `v`.
    pub(crate) fn decides(&self, what: &str, at: Span, v: &Value) {
        if let Some(log) = self.log() {
            log.borrow_mut().line(format!("{what} {}: {}", self.source(at), self.told(at, v)));
        }
    }

    /// An arm of a `match` is taken.
    pub(crate) fn takes(&self, arm: Span) {
        if let Some(log) = self.log() {
            log.borrow_mut().line(format!("takes {}", self.source(arm)));
        }
    }

    /// A statement ran.
    pub(crate) fn did(&self, env: &Env, s: &Stmt, end: &Halted<Flow>) {
        let Some(log) = self.log() else { return };
        let (now, at) = match &s.kind {
            StmtKind::Let { name, .. } => (env.get(*name), s.span),
            StmtKind::Assign { place, .. } | StmtKind::Mutate { place, .. } => match &place.root {
                PlaceRoot::State(s) => (self.world.states.get(s.index()), self.prog.state(*s).info.name_span),
                PlaceRoot::Local { name, .. } => (env.get(*name), place.span),
                PlaceRoot::Device(_) => (None, place.span),
            },
            // What is in them has its own lines, or is a call.
            _ => return,
        };
        let now = now.filter(|_| end.is_ok()).map(|v| format!("  now {}", self.told(at, v)));
        log.borrow_mut().line(format!("{}{}", self.source(s.span), now.unwrap_or_default()));
    }
}
