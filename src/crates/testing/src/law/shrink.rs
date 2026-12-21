//! A smaller trace that still breaks the law: fewer calls, a smaller start world, smaller arguments.

use super::start::is_lawful;
use super::verdict::{Verdict, holds_at_start, verdict};
use crate::scenario::Ctx;
use crate::shrink::candidates;
use crate::trace::{TraceRun, replay};
use spec_lang_engine::{Event, Value};
use spec_lang_ir::*;
use spec_lang_world::Rng;
use std::rc::Rc;

/// A smaller lawful start world on which the same calls still break the law.
fn shrink_start(
    ctx: &Ctx<'_>,
    law: &LawDecl,
    mut best: TraceRun,
    others: &[(String, Value)],
    budget: &mut u32,
) -> TraceRun {
    let Some(start) = best.start.clone() else { return best };
    let steps: Vec<Rc<Event>> = best.steps.iter().map(|(e, _)| e.clone()).collect();
    let mut world = start;
    let mut changed = true;
    while changed && *budget > 0 {
        changed = false;
        for i in 0..world.states.len() {
            for c in candidates(&world.states[i]) {
                if *budget == 0 {
                    return best;
                }
                *budget -= 1;
                let Ok(mut it) = ctx.interp() else { return best };
                if !matches!(it.conform(&c, &ctx.prog.states[i].ty), Ok(None)) {
                    continue;
                }
                let mut w = world.clone();
                w.states[i] = c;
                let alone =
                    TraceRun { start: Some(w.clone()), prefix: Vec::new(), steps: Vec::new(), worlds: vec![w.clone()] };
                let allowed = matches!(is_lawful(ctx, &alone, &mut Rng::new(0)), Ok(true));
                if !allowed || !holds_at_start(ctx, law, &alone, others) {
                    continue;
                }
                if let Ok(r) = replay(ctx, &Some(w.clone()), &[], &steps)
                    && matches!(verdict(ctx, law, &r, r.steps.len(), others), Verdict::False)
                {
                    world = w;
                    best = r;
                    changed = true;
                    break;
                }
            }
        }
    }
    best
}

/// Drop calls, prefix and trace alike, while the law stays false.
pub(super) fn shrink(ctx: &Ctx<'_>, law: &LawDecl, run: TraceRun, others: &[(String, Value)]) -> TraceRun {
    let mut prefix: Vec<Rc<Event>> = run.prefix.iter().map(|(e, _)| e.clone()).collect();
    let mut steps: Vec<Rc<Event>> = run.steps.iter().map(|(e, _)| e.clone()).collect();
    let mut best = run;
    let mut budget: u32 = 400;
    let mut changed = true;
    while changed && budget > 0 {
        changed = false;
        for in_prefix in [false, true] {
            let mut i = 0;
            loop {
                let len = if in_prefix { prefix.len() } else { steps.len() };
                if i >= len {
                    break;
                }
                let (mut p, mut s) = (prefix.clone(), steps.clone());
                if in_prefix {
                    p.remove(i);
                } else {
                    s.remove(i);
                }
                budget = budget.saturating_sub(1);
                match replay(ctx, &best.start, &p, &s) {
                    Ok(r) if matches!(verdict(ctx, law, &r, r.steps.len(), others), Verdict::False) => {
                        prefix = p;
                        steps = s;
                        best = r;
                        changed = true;
                    }
                    _ => i += 1,
                }
            }
        }
        // Then a smaller start world, then smaller arguments.
        best = shrink_start(ctx, law, best, others, &mut budget);
        // Smaller arguments, one at a time.
        for in_prefix in [false, true] {
            let len = if in_prefix { prefix.len() } else { steps.len() };
            for i in 0..len {
                let e = if in_prefix { prefix[i].clone() } else { steps[i].clone() };
                let params = &ctx.prog.rule(e.rule).params;
                for (a, p) in params.iter().enumerate() {
                    for c in candidates(&e.args[a]) {
                        if budget == 0 {
                            return best;
                        }
                        budget -= 1;
                        let Ok(mut it) = ctx.interp() else { return best };
                        if !matches!(it.conform(&c, &p.ty), Ok(None)) {
                            continue;
                        }
                        let mut args = e.args.clone();
                        args[a] = c;
                        let smaller = Rc::new(Event { rule: e.rule, args });
                        let (mut pr, mut st) = (prefix.clone(), steps.clone());
                        if in_prefix {
                            pr[i] = smaller.clone();
                        } else {
                            st[i] = smaller.clone();
                        }
                        if let Ok(r) = replay(ctx, &best.start, &pr, &st)
                            && matches!(verdict(ctx, law, &r, r.steps.len(), others), Verdict::False)
                        {
                            prefix = pr;
                            steps = st;
                            best = r;
                            changed = true;
                            break;
                        }
                    }
                }
            }
        }
    }
    best
}
