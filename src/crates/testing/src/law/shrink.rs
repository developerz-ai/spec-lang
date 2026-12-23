//! A smaller run that breaks the law the same way: fewer calls, a smaller start world, smaller arguments.

use super::start::{Admitted, admits};
use super::verdict::{Break, judge};
use super::{Law, Others, never_allowed};
use crate::scenario::Ctx;
use crate::shrink::candidates;
use crate::trace::{Choice, Next, TraceRun, replay};
use spec_lang_engine::machine::faults::Planned;
use spec_lang_engine::{Event, Value, World};
use spec_lang_ir::Ty;
use spec_lang_world::Rng;
use std::rc::Rc;

/// Runs tried while shrinking one counterexample.
const BUDGET: u32 = 400;

type Choices = Vec<Choice>;

/// The smallest run found that breaks the law as `run` does, cut where it breaks it.
pub(super) fn shrink(ctx: &Ctx<'_>, law: &Law<'_>, run: TraceRun, others: &Others, broke: Break) -> (TraceRun, Break) {
    let mut s = Shrinker { ctx, law, others, best: run.cut(broke.at), broke, budget: BUDGET };
    while s.budget > 0 {
        let smaller = [s.fewer_faults(), s.drop_calls(), s.shrink_start(), s.shrink_arguments()];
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
    fn keep(&mut self, start: &Option<World>, prefix: &Choices, steps: &Choices) -> bool {
        let Ok(run) = replay(self.ctx, &self.law.moves, start, self.best.seed, self.best.faults, prefix, steps) else {
            return false;
        };
        let Some(found) = judge(self.ctx, self.law, &run.trace(), self.others) else { return false };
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

    fn choices(&self) -> [Choices; 2] {
        [&self.best.before, &self.best.after].map(|part| part.choices().to_vec())
    }

    /// Of a trace whose faults are planned: none of them, then one call less, then only the first.
    fn fewer_faults(&mut self) -> bool {
        let Some(plan) = self.best.faults.filter(|plan| *plan != Planned::NOTHING) else { return false };
        let sooner = plan.from.checked_sub(1).map(|from| Planned { from, ..plan });
        let one = plan.on.then_some(Planned { on: false, ..plan });
        let fewer = [Some(Planned::NOTHING), one, sooner].into_iter().flatten();
        let [prefix, steps] = self.choices();
        let start = self.best.start.clone();
        for faults in fewer {
            let was = self.best.faults.replace(faults);
            if self.spend() && self.keep(&start, &prefix, &steps) {
                return true;
            }
            self.best.faults = was;
        }
        false
    }

    /// Drop calls and what else happened, that of the trace first, then that before it.
    fn drop_calls(&mut self) -> bool {
        let mut changed = false;
        for part in [1, 0] {
            let mut i = 0;
            while i < self.choices()[part].len() && self.spend() {
                let mut calls = self.choices();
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
                let [prefix, steps] = self.choices();
                if lawful && self.keep(&Some(world.clone()), &prefix, &steps) {
                    return Some(world);
                }
            }
        }
        None
    }

    /// Smaller arguments, one at a time, and what waits in the order it was asked for.
    fn shrink_arguments(&mut self) -> bool {
        let mut changed = false;
        for part in [0, 1] {
            let mut i = 0;
            while let Some(choice) = self.choices()[part].get(i).cloned() {
                match choice.next {
                    Next::Call(event) => {
                        let params = event.rule().map_or(&[][..], |r| &self.ctx.prog.rule(r).params);
                        for (a, p) in params.iter().enumerate() {
                            changed |= self.shrink_argument(part, i, a, &p.ty);
                        }
                    }
                    Next::Ready(n @ 1..) => changed |= self.shrink_place(part, i, n, Next::Ready),
                    Next::Again(n @ 1..) => changed |= self.shrink_place(part, i, n, Next::Again),
                    Next::Due(n @ 1..) => changed |= self.shrink_place(part, i, n, Next::Due),
                    Next::Advance(by) => changed |= self.shrink_advance(part, i, by),
                    Next::Ready(0) | Next::Again(0) | Next::Due(0) | Next::Crash => {}
                }
                i += 1;
            }
        }
        changed
    }

    /// One that waits before the `n`-th: what stands behind it can go then.
    fn shrink_place(&mut self, part: usize, i: usize, n: u32, next: fn(u32) -> Next) -> bool {
        [0, n / 2, n - 1].into_iter().any(|n| self.spend() && self.replace(part, i, next(n)))
    }

    /// Only the first thing that is due, or less time: a length that the program names, or half of it.
    fn shrink_advance(&mut self, part: usize, i: usize, by: i128) -> bool {
        let shorter = self.ctx.durations().iter().copied().chain([1, by / 2]).filter(|d| (1..by).contains(d));
        let mut shorter: Vec<i128> = shorter.collect();
        shorter.sort_unstable();
        let shorter = shorter.into_iter().map(Next::Advance);
        std::iter::once(Next::Due(0)).chain(shorter).any(|c| self.spend() && self.replace(part, i, c))
    }

    fn shrink_argument(&mut self, part: usize, i: usize, a: usize, ty: &Ty) -> bool {
        // A run that got shorter no longer has the call.
        let Some(event) = self.choices()[part].get(i).and_then(|c| c.call().cloned()) else { return false };
        for c in candidates(&event.args[a]) {
            if !self.spend() {
                return false;
            }
            if !self.is_of(&c, ty) {
                continue;
            }
            let mut args = event.args.clone();
            args[a] = c;
            if self.replace(part, i, Next::Call(Rc::new(Event { source: event.source, args }))) {
                return true;
            }
        }
        false
    }

    /// Something else in the place of the `i`-th choice. Which of several comes first while it happens is drawn as before.
    fn replace(&mut self, part: usize, i: usize, by: Next) -> bool {
        let mut choices = self.choices();
        choices[part][i].next = by;
        let start = self.best.start.clone();
        self.keep(&start, &choices[0], &choices[1])
    }

    /// Whether the value is one of the type.
    fn is_of(&self, v: &Value, ty: &Ty) -> bool {
        self.ctx.interp().is_ok_and(|mut it| matches!(it.conform_whole(v, ty), Ok(None)))
    }
}
