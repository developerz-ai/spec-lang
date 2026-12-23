//! What a law says of one trace that somebody made up.

use super::Law;
use super::runs::Runs;
use super::verdict::{claim, judge};
use crate::sampler::Said;
use crate::scenario::Ctx;
use crate::trace::{Choice, Start, replay};
use spec_lang_diag::Diag;
use spec_lang_engine::{Env, Event, Value, World};
use spec_lang_ir::LawDecl;
use std::rc::Rc;

/// The law on the trace of `calls` from `start`, its other parameters `others` in their order.
pub(crate) fn says(
    ctx: &Ctx<'_>,
    law: &Law<'_>,
    start: &World,
    calls: &[Rc<Event>],
    others: &[Value],
) -> Result<Said, Diag> {
    if law.decl.is_of_pairs() {
        // Whoever asks makes up one row of calls.
        return Err(Diag::unsupported(law.decl.info.name_span, "a law over two traces, asked of one"));
    }
    let choices: Vec<Choice> = calls.iter().cloned().map(Choice::calls).collect();
    let run = replay(ctx, &law.moves, &Start::Drawn(start.clone()), ctx.cfg.seed, None, &[], &choices)?;
    let others = law.decl.others().zip(others).map(|(p, v)| (p.name.to_string(), v.clone())).collect();
    let runs = Runs::One(run);
    let broke = judge(ctx, law, &runs.places(), &others).map(|b| (b.at, b.how.stopped()));
    Ok(Said { broke, worlds: runs.first().worlds.clone() })
}

/// A law over values with `args` in the order of its parameters. It reads no state, so `start` is only where it is asked.
pub(crate) fn says_of_values(ctx: &Ctx<'_>, law: &LawDecl, start: &World, args: &[Value]) -> Result<Said, Diag> {
    let (mut it, mut env) = (ctx.interp()?, Env::default());
    law.params.iter().zip(args).for_each(|(p, v)| env.push(p.name, v.clone()));
    let broke = claim(ctx, law, &mut it, &mut env).map(|how| (0, how.stopped()));
    Ok(Said { broke, worlds: vec![start.clone()] })
}
