//! What a trace starts from: a random lawful world, and the law's other parameters.

use super::verdict::{Verdict, verdict};
use crate::generate::{Draw, Pools, value};
use crate::scenario::Ctx;
use crate::trace::TraceRun;
use spec_lang_diag::Diag;
use spec_lang_engine::{Value, World};
use spec_lang_ir::*;
use spec_lang_world::Rng;

/// Tries to draw one lawful start world.
const WORLD_TRIES: u32 = 200;

/// A world drawn from the states' types (claims included) on which every
/// law of the program holds: the card's "any world its types, flows and laws
/// allow". `None` when no try met every law; the trace then starts reached.
pub(super) fn lawful_world(ctx: &Ctx<'_>, rng: &mut Rng) -> Result<Option<World>, Diag> {
    let prog = ctx.prog;
    let mut it = ctx.interp()?;
    let pools = Pools::default();
    for _ in 0..WORLD_TRIES {
        let mut states = Vec::new();
        for s in &prog.states {
            let mut draw = Draw::new(rng, &pools, &ctx.shapes);
            states.push(value(&mut it, &mut draw, &s.ty).map_err(|e| e.into_diag(s.info.span))?);
        }
        let w = World { states };
        let run = TraceRun { start: Some(w.clone()), prefix: Vec::new(), steps: Vec::new(), worlds: vec![w.clone()] };
        if is_lawful(ctx, &run, rng)? {
            return Ok(Some(w));
        }
    }
    Ok(None)
}

/// Every law of the program holds on the run's start world alone.
pub(super) fn is_lawful(ctx: &Ctx<'_>, run: &TraceRun, rng: &mut Rng) -> Result<bool, Diag> {
    for law in &ctx.prog.laws {
        let Some((ti, _)) = law.trace() else { continue };
        let others = other_params(ctx, law, ti, run, rng)?;
        if !matches!(verdict(ctx, law, run, 0, &others), Verdict::Holds) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Parameters besides the trace, generated after it so numbers can lean on
/// keys that occur somewhere in the trace.
pub(super) fn other_params(
    ctx: &Ctx<'_>,
    law: &LawDecl,
    ti: usize,
    run: &TraceRun,
    rng: &mut Rng,
) -> Result<Vec<(String, Value)>, Diag> {
    let pools = Pools::from_worlds(ctx.prog, run.worlds.iter());
    let mut it = ctx.interp()?;
    let mut out = Vec::new();
    for (i, p) in law.params.iter().enumerate() {
        if i != ti {
            let mut draw = Draw::new(rng, &pools, &ctx.shapes);
            out.push((p.name.clone(), value(&mut it, &mut draw, &p.ty).map_err(|e| e.into_diag(p.span))?));
        }
    }
    Ok(out)
}
