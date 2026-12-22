//! A smaller run that breaks the law the same way: fewer calls, a smaller start world, smaller arguments.

use super::start::{Admitted, admits};
use super::verdict::{Break, judge};
use super::{Law, Others, never_allowed};
use crate::scenario::Ctx;
use crate::shrink::candidates;
use crate::trace::{TraceRun, replay};
use spec_lang_engine::{Event, Value, World};
use spec_lang_ir::Ty;
use spec_lang_world::Rng;
use std::rc::Rc;

/// Runs tried while shrinking one counterexample.
const BUDGET: u32 = 400;

type Calls = Vec<Rc<Event>>;

/// The smallest run found that breaks the law as `run` does, cut where it breaks it.
pub(super) fn shrink(ctx: &Ctx<'_>, law: &Law<'_>, run: TraceRun, others: &Others, broke: Break) -> (TraceRun, Break) {
    let mut s = Shrinker { ctx, law, others, best: run.cut(broke.at), broke, budget: BUDGET };
    while s.budget > 0 {
        let smaller = [s.drop_calls(), s.shrink_start(), s.shrink_arguments()];
        if !smaller.contains(&true) {
            break;
        }
    }
    (s.best, s.broke)
}

struct Shrinker<'a, 'c, 'p> {
    ctx: &'a Ctx<'c>,
    law: &'a Law<'p>,
    others: &'a Others,
    best: TraceRun,
    broke: Break,
    budget: u32,
}

impl Shrinker<'_, '_, '_> {
    /// Runs these calls and keeps the run, up to where it breaks the law, when it does so the same way.
    fn keep(&mut self, start: &Option<World>, prefix: &Calls, steps: &Calls) -> bool {
        let Ok(run) = replay(self.ctx, start, prefix, steps) else { return false };
        let Some(found) = judge(self.ctx, self.law, &run, self.others) else { return false };
        if !found.how.is_like(&self.broke.how) || never_allowed(self.law, &run, &found) {
            return false;
        }
        (self.best, self.broke) = (run.cut(found.at), found);
        true
    }

    fn spend(&mut self) -> bool {
        let left = self.budget > 0;
        self.budget = self.budget.saturating_sub(1);
        left
    }

    fn calls(&self) -> [Calls; 2] {
        [&self.best.prefix, &self.best.steps].map(|calls| calls.iter().map(|(e, _)| e.clone()).collect())
    }

    /// Drop calls, those of the trace first, then those before it.
    fn drop_calls(&mut self) -> bool {
        let mut changed = false;
        for part in [1, 0] {
            let mut i = 0;
            while i < self.calls()[part].len() && self.spend() {
                let mut calls = self.calls();
                calls[part].remove(i);
                let start = self.best.start.clone();
                if self.keep(&start, &calls[0], &calls[1]) {
                    changed = true;
                } else {
                    i += 1;
                }
            }
        }
        changed
    }

    /// A smaller start world, when it was drawn, that is still lawful.
    fn shrink_start(&mut self) -> bool {
        let mut changed = false;
        while let Some(world) = self.smaller_start() {
            changed = true;
            self.best.start = Some(world);
        }
        changed
    }

    fn smaller_start(&mut self) -> Option<World> {
        let start = self.best.start.clone()?;
        for (i, state) in self.ctx.prog.states.iter().enumerate() {
            for c in candidates(&start.states[i]) {
                if !self.spend() {
                    return None;
                }
                if !self.is_of(&c, &state.ty) {
                    continue;
                }
                let mut world = start.clone();
                world.states[i] = c;
                let lawful =
                    !matches!(admits(self.ctx, self.law, &world, &mut Rng::new(0)), Ok(Admitted::No(_)) | Err(_));
                let [prefix, steps] = self.calls();
                if lawful && self.keep(&Some(world.clone()), &prefix, &steps) {
                    return Some(world);
                }
            }
        }
        None
    }

    /// Smaller arguments, one at a time.
    fn shrink_arguments(&mut self) -> bool {
        let mut changed = false;
        for part in [0, 1] {
            let mut i = 0;
            while let Some(event) = self.calls()[part].get(i).cloned() {
                let params = event.rule().map_or(&[][..], |r| &self.ctx.prog.rule(r).params);
                for (a, p) in params.iter().enumerate() {
                    changed |= self.shrink_argument(part, i, a, &p.ty);
                }
                i += 1;
            }
        }
        changed
    }

    fn shrink_argument(&mut self, part: usize, i: usize, a: usize, ty: &Ty) -> bool {
        // A run that got shorter no longer has the call.
        let Some(event) = self.calls()[part].get(i).cloned() else { return false };
        for c in candidates(&event.args[a]) {
            if !self.spend() {
                return false;
            }
            if !self.is_of(&c, ty) {
                continue;
            }
            let mut args = event.args.clone();
            args[a] = c;
            let mut calls = self.calls();
            calls[part][i] = Rc::new(Event { source: event.source, args });
            let start = self.best.start.clone();
            if self.keep(&start, &calls[0], &calls[1]) {
                return true;
            }
        }
        false
    }

    /// Whether the value is one of the type.
    fn is_of(&self, v: &Value, ty: &Ty) -> bool {
        self.ctx.interp().is_ok_and(|mut it| matches!(it.conform(v, ty), Ok(None)))
    }
}
