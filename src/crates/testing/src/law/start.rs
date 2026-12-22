//! What a trace starts from: a random lawful world, and the law's other parameters.

use super::verdict::{How, ask};
use super::{Law, Others};
use crate::generate::{Draw, Pools, value};
use crate::scenario::Ctx;
use crate::trace::TraceRun;
use spec_lang_diag::Diag;
use spec_lang_engine::{Value, World};
use spec_lang_ir::{LawDecl, LawId, Ty};
use spec_lang_world::Rng;
use std::collections::BTreeSet;
use std::rc::Rc;

/// Tries to draw one lawful start world.
const WORLD_TRIES: u32 = 200;

/// A world drawn for a trace to start from.
pub(super) struct Drawn {
    pub(super) world: World,
    /// The other parameters with which the law itself cannot be evaluated on this world: the trace is judged with
    /// these.
    pub(super) broke_with: Option<Others>,
}

/// What the laws that narrow a law's starts say of a world.
pub(super) enum Admitted {
    /// This one is false of it.
    No(LawId),
    Yes,
    /// The law itself cannot be evaluated on it with these parameters. That is no reason to look elsewhere.
    Breaks(Others),
}

/// A world drawn from the states' types (claims included) on which none of the laws that narrow the starts of `law` is
/// false: the card's "any world its types, flows and laws allow". When no try gave one, the laws that were false; the
/// trace then starts reached.
pub(super) fn lawful_world(
    ctx: &Ctx<'_>,
    law: &Law<'_>,
    rng: &mut Rng,
) -> Result<Result<Drawn, BTreeSet<LawId>>, Diag> {
    let mut it = ctx.interp()?;
    let pools = Pools::default();
    let mut refused_by = BTreeSet::new();
    for _ in 0..WORLD_TRIES {
        let mut states = Vec::new();
        for s in &ctx.prog.states {
            let mut draw = Draw::new(rng, &pools, &ctx.shapes);
            states.push(value(&mut it, &mut draw, &s.ty).map_err(|e| e.into_diag(s.info.span))?);
        }
        let world = World::new(states);
        match admits(ctx, law, &world, rng)? {
            Admitted::No(by) => {
                refused_by.insert(by);
            }
            Admitted::Yes => return Ok(Ok(Drawn { world, broke_with: None })),
            Admitted::Breaks(others) => return Ok(Ok(Drawn { world, broke_with: Some(others) })),
        }
    }
    Ok(Err(refused_by))
}

/// Asks the laws that narrow the starts of `law` about a world alone, in their order, each with parameters of its own.
/// Only a clean `false` says no: another law that cannot be evaluated is red by its own check and hides no world.
pub(super) fn admits(ctx: &Ctx<'_>, law: &Law<'_>, world: &World, rng: &mut Rng) -> Result<Admitted, Diag> {
    let alone = TraceRun::at(world.clone());
    let mut breaks = None;
    let still = Value::Trace(Rc::new(alone.trace()));
    for l in &law.starts_under {
        let asked = ctx.prog.law(*l);
        let others = other_params(ctx, asked, &alone, rng)?;
        match ask(ctx, asked, still.clone(), &others) {
            None => {}
            Some(How::False) => return Ok(Admitted::No(*l)),
            Some(How::Stopped(_)) if *l == law.id => breaks = Some(others),
            Some(How::Stopped(_)) => {}
        }
    }
    Ok(breaks.map_or(Admitted::Yes, Admitted::Breaks))
}

/// Parameters besides the trace, generated after it so numbers can lean on
/// keys that occur somewhere in the trace.
pub(super) fn other_params(ctx: &Ctx<'_>, law: &LawDecl, run: &TraceRun, rng: &mut Rng) -> Result<Others, Diag> {
    let pools = Pools::from_worlds(ctx.prog, run.worlds.iter());
    let mut it = ctx.interp()?;
    let mut out = Vec::new();
    for p in law.params.iter().filter(|p| !matches!(p.ty, Ty::Trace(_))) {
        let mut draw = Draw::new(rng, &pools, &ctx.shapes);
        out.push((p.name.clone(), value(&mut it, &mut draw, &p.ty).map_err(|e| e.into_diag(p.span))?));
    }
    Ok(out)
}
