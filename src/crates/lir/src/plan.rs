//! What a program asks of a target beyond plain meaning, and what a target answers that cannot give it: a program is
//! never built with a claim, a place or a budget quietly dropped (`docs/idea/10-compiler-and-ir.md`).

use crate::{Lir, Manifest};
use spec_lang_diag::Diag;
use spec_lang_syntax::Span;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Need {
    /// A machine body, an atomic place, a device, an owned value.
    Machine,
    /// `@alloc(none)`.
    NoAlloc,
    /// Two places in one build.
    Places,
    /// `Replicated` below `linear`.
    Replicated,
    /// Events, timers, deadlines or tasks in an app: a kernel that runs in real time and survives a stop.
    Kernel,
    /// A foreign body in the target's language, when checks are linked.
    Foreign,
}

/// One need, and what asks for it.
#[derive(Clone, Debug)]
pub struct Asked {
    pub need: Need,
    /// The declaration, by its whole name.
    pub decl: String,
    pub at: Span,
    pub what: String,
}

/// What the app asks for, or without one the program's checks. The lowering makes nothing yet that asks for anything.
pub fn needs(_lir: &Lir, _app: Option<&Manifest>) -> Vec<Asked> {
    Vec::new()
}

/// One refusal per need the target does not take.
pub fn refuse(asked: &[Asked], target: &str, takes: &[Need]) -> Result<(), Vec<Diag>> {
    let refused = asked.iter().filter(|a| !takes.contains(&a.need));
    let refused: Vec<Diag> = refused
        .map(|a| {
            let what = format!("the target `{target}` cannot keep {}", a.what);
            Diag::error("E-PLAN-REFUSED", a.at, what).with_decl(a.decl.clone())
        })
        .collect();
    if refused.is_empty() { Ok(()) } else { Err(refused) }
}
