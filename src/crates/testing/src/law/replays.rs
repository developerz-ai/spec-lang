//! Whether the calls of a run, made one after the other as a test makes them, do what the run did: behind each call a test
//! lets happen all it caused, and time moves for every rule that waits for it, not only for those of the trace.

use super::Law;
use crate::scenario::Ctx;
use crate::trace::{Choice, Next, TraceRun, traced};
use spec_lang_engine::machine::policy::Policy;
use spec_lang_engine::{Event, Interp, Outcome, Value, World};
use spec_lang_ir::{ERR_TAG, OK_TAG};
use std::rc::Rc;

/// The world before the choice at `last` in `run` and the one at its end, made so. `None` where something else happened
/// between two calls, a call replied something else, or which of several came first was drawn: a test draws it again.
pub(super) fn as_a_test(ctx: &Ctx<'_>, law: &Law<'_>, run: &TraceRun, last: usize) -> Option<[World; 2]> {
    let mut it = traced(ctx, &law.moves, &run.start, run.seed).ok()?;
    (it.machine.policy, it.machine.log) = (Policy::default(), None);
    for (choice, made, _) in run.before.turns() {
        does(&mut it, choice, run.prefix.get(made)?)?;
    }
    let mut before = it.world.clone();
    for (i, (choice, made, _)) in run.after.turns().enumerate() {
        if i == last {
            before = it.world.clone();
        }
        does(&mut it, choice, run.steps.get(made)?)?;
    }
    Some([before, it.world])
}

/// Does `choice` and all it causes, which so is no choice of its own. `made` are the steps that it was in the run.
fn does(it: &mut Interp<'_>, choice: &Choice, made: &[(Rc<Event>, Value)]) -> Option<()> {
    for (device, field, v) in &choice.registers {
        it.world.put(*device, *field, v.clone());
    }
    match &choice.next {
        Next::Call(e) => {
            let gave = match it.step(e.rule()?, e.args.clone()).ok()? {
                Outcome::Ok(v) => (OK_TAG, v),
                Outcome::Refused(f) => (ERR_TAG, Value::Failure(f)),
            };
            // A task that begins makes no step yet.
            let replied = made.first().map(|(_, reply)| reply);
            let is_so = |reply: &Value| matches!(reply, Value::Variant(_, tag, xs) if *tag == gave.0 && xs.first().is_none_or(|x| *x == gave.1));
            if !replied.is_none_or(is_so) {
                return None;
            }
        }
        Next::Crash => it.crash().ok()?,
        Next::Advance(by) => it.advance(*by).ok()?,
        Next::Ready(_) => return Some(()),
        // A delivery that comes again, and one of several that are due, are nothing a test asks for.
        Next::Again(_) | Next::Due(_) => return None,
    }
    while it.waiting() > 0 {
        if it.waiting() > 1 || !it.run_ready(0).ok()? {
            return None;
        }
    }
    Some(())
}
