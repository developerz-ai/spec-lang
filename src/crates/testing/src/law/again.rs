//! A counterexample of an earlier run, on the program as it is.

use super::start::{Admitted, admits};
use super::verdict::judge;
use super::{Law, broken, never_allowed, shown};
use crate::counterexample::{BrokenTrace, Counterexample, Ended};
use crate::found::{Found, Since};
use crate::report::Traces;
use crate::scenario::Ctx;
use crate::trace::{Choice, replay};
use spec_lang_engine::{Interp, Value};
use spec_lang_ir::*;
use spec_lang_world::{Rng, Weight};

/// What `found` shows of the law, and the one trace it was judged on. `None` when the law holds of it, or when it is
/// no trace of this law any more: a rule that is not traced, a value of another type, a start the laws rule out.
pub(crate) fn again(ctx: &Ctx<'_>, l: LawId, found: Found, since: Since) -> Option<(Ended, Traces)> {
    let law = Law::new(ctx.prog, l)?;
    let Counterexample::Trace(t) = found.case else { return None };
    if !fits(ctx, &law, &t)? {
        return None;
    }
    let run = replay(ctx, &law.moves, &t.start, t.seed, t.faults, &t.prefix, &t.steps).ok()?;
    let broke = judge(ctx, &law, &run.trace(), &t.others)?;
    if broke.how.weight() != Weight::Failed || never_allowed(&law, &run, &broke) {
        return None;
    }
    let traces = Traces::one(run.steps.len(), run.start.is_some());
    let ended = match since {
        Since::Nothing => shown(ctx, &law, run, t.others, &broke, found.how, found.from),
        Since::Edits => broken(ctx, &law, run, t.others, found.how, found.from),
    };
    Some((ended, traces))
}

fn fits(ctx: &Ctx<'_>, law: &Law<'_>, t: &BrokenTrace) -> Option<bool> {
    let p = ctx.prog;
    let mut it = ctx.interp().ok()?;
    let mut conform = |vs: &[&Value], tys: &[&Ty]| conforms(&mut it, vs, tys);
    let mut calls = |choices: &[Choice], rules: &[RuleId]| {
        choices.iter().filter_map(Choice::call).all(|e| {
            let Some(rule) = e.rule().filter(|r| rules.contains(r)) else { return false };
            let tys: Vec<&Ty> = p.rule(rule).params.iter().map(|q| &q.ty).collect();
            conform(&e.args.iter().collect::<Vec<_>>(), &tys)
        })
    };
    let called = calls(&t.prefix, &law.moves.prefix) && calls(&t.steps, &law.moves.calls);
    let others: Vec<&Value> = t.others.iter().map(|(_, v)| v).collect();
    let asked: Vec<&Ty> = law.decl.params.iter().map(|q| &q.ty).filter(|ty| !matches!(ty, Ty::Trace(_))).collect();
    let starts = match &t.start {
        None => true,
        Some(w) => {
            let tys: Vec<&Ty> = p.states.iter().map(|s| &s.ty).collect();
            conform(&w.states.iter().collect::<Vec<_>>(), &tys)
                && !matches!(admits(ctx, law, w, &mut Rng::new(0)), Ok(Admitted::No(_)) | Err(_))
        }
    };
    Some(called && starts && conform(&others, &asked))
}

fn conforms(it: &mut Interp<'_>, vs: &[&Value], tys: &[&Ty]) -> bool {
    vs.len() == tys.len() && vs.iter().zip(tys).all(|(v, ty)| matches!(it.conform_whole(v, ty), Ok(None)))
}
