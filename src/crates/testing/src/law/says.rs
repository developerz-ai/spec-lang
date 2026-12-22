//! What a law says of one trace that somebody made up.

use super::Law;
use super::verdict::{How, judge};
use crate::sampler::Said;
use crate::scenario::Ctx;
use crate::trace::{Choice, replay};
use spec_lang_diag::Diag;
use spec_lang_engine::{Event, Value, World};
use spec_lang_ir::Ty;
use std::rc::Rc;

/// The law on the trace of `calls` from `start`, its other parameters `others` in their order.
pub(crate) fn says(
    ctx: &Ctx<'_>,
    law: &Law<'_>,
    start: &World,
    calls: &[Rc<Event>],
    others: &[Value],
) -> Result<Said, Diag> {
    let choices: Vec<Choice> = calls.iter().cloned().map(Choice::calls).collect();
    let run = replay(ctx, &law.moves, &Some(start.clone()), ctx.cfg.seed, &[], &choices)?;
    let named = law.decl.params.iter().filter(|p| !matches!(p.ty, Ty::Trace(_)));
    let others = named.zip(others).map(|(p, v)| (p.name.clone(), v.clone())).collect();
    let broke = judge(ctx, law, &run.trace(), &others).map(|b| match b.how {
        How::False => (b.at, None),
        How::Stopped(d) => (b.at, Some(d)),
    });
    Ok(Said { broke, worlds: run.worlds })
}
