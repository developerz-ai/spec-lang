//! What no check says and no question may hold, for a private value is in the only input that was found: which rule it is,
//! what the change does to it and where a check has to look. The names are the program's; no value is said.

use super::{Asker, Cost};
use crate::diff::Answer;
use crate::gave::Gave;
use crate::pin::Pin;
use crate::story::words;
use spec_lang_ir::*;
use spec_lang_mutate::{Mutant, Op};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hidden {
    pub about: Cost,
    /// The `fn` or the rule that was asked.
    pub decl: String,
    /// How it ends today, and how with the change: `it is refused: not found`.
    pub today: String,
    pub otherwise: String,
    /// What is called first, each once, in the order of their first calls.
    pub after: Vec<String>,
    /// What tells the two apart: the states and what is sent, or nothing but the reply.
    pub reads: Vec<String>,
    /// The parameters and states whose value is private.
    pub private: Vec<String>,
    /// The place and the text that decide it, and the one with which it would be otherwise.
    pub op: Op,
    pub at: String,
    pub was: String,
    pub is: String,
}

impl Asker<'_> {
    pub(super) fn hidden(&self, m: &Mutant, both: &[Answer; 2], pins: &[Pin<'_>; 2]) -> Hidden {
        let p = self.p();
        let name = |d: DeclRef| p.qualified(p.info(d));
        let ends = |x: &Answer| match &x.gave {
            Gave::Refused(f) => format!("it is refused: {}", words(&f.name)),
            _ => "it goes through".to_string(),
        };
        Hidden {
            about: self.costs.cost(m, both),
            decl: name(both[0].call.to),
            today: ends(&both[0]),
            otherwise: ends(&both[1]),
            after: once(both[0].before.iter().map(|c| name(c.to))),
            reads: once(both.iter().filter(|x| x.is_alike).flat_map(|x| &x.left).map(|x| x.place.name(p))),
            private: once(pins.iter().flat_map(Pin::holes)),
            op: m.op,
            at: p.location(m.span).to_string(),
            was: m.was(p).to_string(),
            is: m.text.clone(),
        }
    }
}

/// Each of them once, in this order.
fn once(all: impl Iterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    all.for_each(|x| {
        if !out.contains(&x) {
            out.push(x)
        }
    });
    out
}
