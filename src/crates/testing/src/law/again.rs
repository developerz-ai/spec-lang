//! A counterexample of an earlier run, on the program as it is.

use super::runs::{Runs, Script};
use super::start::{Admitted, admits};
use super::verdict::{Break, judge};
use super::{Breaking, Law, Others, broken, given, never_allowed, shown};
use crate::counterexample::{Counterexample, Ended, Says};
use crate::found::{Found, Since};
use crate::report::{Pairs, Traces};
use crate::scenario::Ctx;
use crate::trace::{Choice, Start, Turn};
use spec_lang_engine::{Interp, Value};
use spec_lang_ir::*;
use spec_lang_world::{Rng, Weight};

/// What `found` shows of the law, and the one trace or pair it was judged on. `None` when the law holds of it, or when it is
/// no trace of this law any more: a rule that is not traced, a value of another type, a start the laws rule out.
pub(crate) fn again(
    ctx: &mut Ctx<'_>,
    l: LawId,
    found: Found,
    since: Since,
    says: Says<'_>,
) -> Option<(Ended, Traces)> {
    let law = Law::new(ctx.prog, l)?;
    let Broken { runs, others, broke, steps } = is_broken(ctx, &law, found.case)?;
    let pairs = law.decl.is_of_pairs().then(Pairs::default);
    let traces = Traces { pairs, ..law.judged(ctx.prog, &runs) };
    let case = Breaking { runs, others, how: found.how, from: found.from, steps };
    let ended = match since {
        Since::Nothing => shown(ctx, &law, case, &broke),
        Since::Edits => broken(ctx, &law, case, says),
    };
    Some((ended, traces))
}

/// Runs the law on this case, for whoever watches. `None` as of [`again`].
pub(crate) fn run_with(ctx: &mut Ctx<'_>, l: LawId, found: Counterexample) -> Option<()> {
    let law = Law::new(ctx.prog, l)?;
    is_broken(ctx, &law, found).map(drop)
}

/// A case of which the law is false, and its runs.
struct Broken {
    runs: Runs,
    others: Others,
    broke: Break,
    /// The evaluation steps that making them took.
    steps: u64,
}

fn is_broken(ctx: &mut Ctx<'_>, law: &Law<'_>, found: Counterexample) -> Option<Broken> {
    let case = Case::of(law, found)?;
    if given(ctx, law).is_err() || !fits(ctx, law, &case)? {
        return None;
    }
    let (runs, made) = ctx.watched.by.metered(|| Runs::replay(ctx, law, &case.script));
    let runs = runs.ok()?;
    let broke = judge(ctx, law, &runs.places(), &case.others)?;
    let is_false = broke.how.weight() == Weight::Failed && !never_allowed(law, &runs, &broke);
    is_false.then_some(Broken { runs, others: case.others, broke, steps: made.steps })
}

/// A counterexample as its runs are made again.
struct Case {
    script: Script,
    others: Others,
}

impl Case {
    /// `None` when it shows another number of traces than the law compares.
    fn of(law: &Law<'_>, found: Counterexample) -> Option<Case> {
        match found {
            Counterexample::Trace(t) if !law.decl.is_of_pairs() => {
                let turns = t.steps.into_iter().map(|c| Turn { first: Some(c), second: None }).collect();
                let script = Script { start: t.start, seed: t.seed, faults: t.faults, prefix: t.prefix, turns };
                Some(Case { script, others: t.others })
            }
            Counterexample::Pair(t) if law.decl.is_of_pairs() => {
                let script = Script { start: t.start, seed: t.seed, faults: None, prefix: t.prefix, turns: t.turns };
                Some(Case { script, others: t.others })
            }
            _ => None,
        }
    }
}

fn fits(ctx: &Ctx<'_>, law: &Law<'_>, case: &Case) -> Option<bool> {
    let p = ctx.prog;
    let mut it = ctx.interp().ok()?;
    let mut conform = |vs: &[&Value], tys: &[&Ty]| conforms(&mut it, vs, tys);
    let mut calls = |choices: &mut dyn Iterator<Item = &Choice>, rules: &[RuleId]| {
        choices.filter_map(Choice::call).all(|e| {
            let Some(rule) = e.rule().filter(|r| rules.contains(r)) else { return false };
            let tys: Vec<&Ty> = p.rule(rule).params.iter().map(|q| &q.ty).collect();
            conform(&e.args.iter().collect::<Vec<_>>(), &tys)
        })
    };
    let mut made = case.script.turns.iter().flat_map(|t| t.first.iter().chain(&t.second));
    let called = calls(&mut case.script.prefix.iter(), &law.moves.prefix) && calls(&mut made, &law.moves.calls);
    let others: Vec<&Value> = case.others.iter().map(|(_, v)| v).collect();
    let asked: Vec<&Ty> = law.decl.others().map(|q| &q.ty).collect();
    let starts = match &case.script.start {
        Start::Given => !law.decl.given.is_empty(),
        _ if !law.decl.given.is_empty() => false,
        Start::Reached => true,
        Start::Drawn(w) => {
            let tys: Vec<&Ty> = p.states.iter().map(|s| &s.ty).collect();
            conform(&w.states.iter().collect::<Vec<_>>(), &tys)
                && !matches!(
                    admits(ctx, &law.starts_under, Some(law.id), w, &mut Rng::new(0)),
                    Ok(Admitted::No(_)) | Err(_)
                )
        }
    };
    Some(called && starts && conform(&others, &asked))
}

fn conforms(it: &mut Interp<'_>, vs: &[&Value], tys: &[&Ty]) -> bool {
    vs.len() == tys.len() && vs.iter().zip(tys).all(|(v, ty)| matches!(it.conform_whole(v, ty), Ok(None)))
}
