//! `@pre`, `@post` and `old(..)`: what a call owes, and what it promises. A condition that is false, or that fails, stops
//! the run: it is a mistake of the program, which no `else` handles.

use super::{R, Why, settle, stop};
use std::cell::Cell;

thread_local! {
    /// The rule of a call that a trace drew, until its own `@pre` is asked.
    static DRAWN: Cell<Option<usize>> = const { Cell::new(None) };
}

/// How a call ends that its own `@pre` rules out, when a trace drew it: it is not made. No check reports it.
const UNOWED: &str = "unowed";

/// Makes a call of `rule` that a trace drew. Whoever draws it is its caller, and does not make one that the rule's own
/// `@pre` rules out: `None`.
pub fn drawn<T>(rule: usize, call: impl FnOnce() -> R<T>) -> R<Option<T>> {
    DRAWN.set(Some(rule));
    let given = call();
    DRAWN.set(None);
    match given {
        Err(h) if matches!(h.why(), Why::Stop { code: UNOWED, .. }) => Ok(None),
        given => given.map(Some),
    }
}

/// Whether the call that has come to the `@pre` of `rule` is the one that a trace drew, not one that a body makes.
pub fn is_drawn(rule: usize) -> bool {
    let is_drawn = DRAWN.get() == Some(rule);
    if is_drawn {
        DRAWN.set(None);
    }
    is_drawn
}

/// `@pre`.
pub fn pre(holds: bool, what: &str) -> R<()> {
    kept("E-CLAIM-PRE", holds, what)
}

/// `@pre` of a rule that a trace may draw a call of.
pub fn owed(is_drawn: bool, holds: bool, what: &str) -> R<()> {
    kept(if is_drawn { UNOWED } else { "E-CLAIM-PRE" }, holds, what)
}

/// `@post`.
pub fn post(holds: bool, what: &str) -> R<()> {
    kept("E-CLAIM-POST", holds, what)
}

fn kept(code: &'static str, holds: bool, what: &str) -> R<()> {
    if holds { Ok(()) } else { Err(stop(code, format!("{what} does not hold"))) }
}

/// `old(..)`: read before the body, also where the condition would not come to it.
pub fn old<T>(before: R<T>, of: &str) -> R<T> {
    let failed =
        |f: super::Failure| stop("E-CLAIM-POST", format!("an `old(..)` of {of} fails {} before the body", f.name));
    settle(before)?.map_err(failed)
}
