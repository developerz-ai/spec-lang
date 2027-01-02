//! A smaller case that breaks the law the same way: fewer calls, a smaller start world, smaller arguments. Of two runs both
//! get smaller together, and what is left of the difference between them is what it takes.

use super::runs::{Runs, Script};
use super::start::{Admitted, admits};
use super::verdict::{Break, How, judge};
use super::{Law, Others, never_allowed};
use crate::scenario::Ctx;
use crate::shrink::{candidates, fails_alike};
use crate::trace::{Choice, Next, Part, Start, TraceRun, Turn};
use spec_lang_diag::Diag;
use spec_lang_engine::machine::faults::Planned;
use spec_lang_engine::{Event, Value};
use spec_lang_ir::{DeclRef, Mode, RuleId, Ty};
use spec_lang_world::Rng;
use std::rc::Rc;

/// Cases tried while shrinking one counterexample.
const BUDGET: u32 = 400;

/// The smallest case found that breaks the law as `runs` do, cut where it breaks it.
pub(super) fn shrink(ctx: &Ctx<'_>, law: &Law<'_>, runs: Runs, others: &Others, broke: Break) -> (Runs, Break) {
    let begins = begins(ctx);
    let mut s = Shrinker { ctx, law, others, begins, best: runs.cut(broke.at), broke, stops: false, budget: BUDGET };
    s.shrink();
    (s.best, s.broke)
}

/// The smallest run found that stops with the same error at the same place as `run`, which `d` stopped.
pub(super) fn shrink_stopped(ctx: &Ctx<'_>, law: &Law<'_>, mut run: TraceRun, d: Diag) -> (TraceRun, Diag) {
    let (others, broke) = (Others::new(), Break { at: run.steps.len(), how: How::Stopped(d.clone()) });
    run.lets_go();
    let (best, begins) = (Runs::One(run), begins(ctx));
    let mut s = Shrinker { ctx, law, others: &others, begins, best, broke, stops: true, budget: BUDGET };
    s.shrink();
    let d = s.broke.how.stopped().unwrap_or(d);
    (s.best.first().clone(), d)
}

/// The states as the program begins.
fn begins(ctx: &Ctx<'_>) -> Vec<Value> {
    ctx.interp().map(|it| it.world.states.clone()).unwrap_or_default()
}

struct Shrinker<'a, 'c, 'p> {
    ctx: &'a Ctx<'c>,
    law: &'a Law<'p>,
    others: &'a Others,
    begins: Vec<Value>,
    best: Runs,
    broke: Break,
    /// It is no law that breaks: the run stops on its way.
    stops: bool,
    budget: u32,
}

/// Where a choice stands.
#[derive(Clone, Copy)]
enum Slot {
    /// On the way to the start.
    Before(usize),
    /// In this turn, of every run that makes it alike.
    Both(usize),
    First(usize),
    Second(usize),
}

impl Script {
    /// Where a choice stands that can be made smaller by itself.
    fn slots(&self) -> Vec<Slot> {
        let after = self.turns.iter().enumerate().flat_map(|(i, turn)| {
            if turn.is_same() { vec![Slot::Both(i)] } else { vec![Slot::First(i), Slot::Second(i)] }
        });
        (0..self.prefix.len()).map(Slot::Before).chain(after).collect()
    }

    fn at(&mut self, slot: Slot) -> Option<&mut Choice> {
        match slot {
            Slot::Before(i) => self.prefix.get_mut(i),
            Slot::Both(i) | Slot::First(i) => self.turns.get_mut(i)?.first.as_mut(),
            Slot::Second(i) => self.turns.get_mut(i)?.second.as_mut(),
        }
    }

    /// With something else there. Which of several comes first while it happens is drawn as before.
    fn with(mut self, slot: Slot, change: impl FnOnce(&mut Choice)) -> Option<Script> {
        change(self.at(slot)?);
        if let Slot::Both(i) = slot {
            let turn = self.turns.get_mut(i)?;
            turn.second.clone_from(&turn.first);
        }
        Some(self)
    }
}

impl Shrinker<'_, '_, '_> {
    fn shrink(&mut self) {
        if self.broke.how.is_at_a_limit() {
            self.what_stopped_alone();
            return;
        }
        while self.budget > 0 {
            let smaller = [
                self.fewer_faults(),
                self.drop_calls(),
                self.join(),
                self.pass_on(),
                self.shrink_start(),
                self.shrink_arguments(),
            ];
            if !smaller.contains(&true) {
                break;
            }
        }
    }

    /// Every run of it goes to the limit again, so one is tried and no more: what stopped, with nothing before it.
    fn what_stopped_alone(&mut self) {
        let mut script = self.script();
        script.prefix.clear();
        script.turns.drain(..script.turns.len() - usize::from(self.stops));
        self.keep(&script);
    }

    /// What makes the best case so far, with what stops it.
    fn script(&self) -> Script {
        let mut script = self.best.script();
        let halted = self.best.first().halted.iter().filter(|_| self.stops);
        script.turns.extend(halted.map(|c| Turn { first: Some(c.clone()), second: None }));
        script
    }

    /// Makes this case and keeps it when it stops as the one before does.
    fn keep_stopped(&mut self, script: &Script) -> bool {
        let Ok(mut run) = script.as_far_as_it_goes(self.ctx, self.law) else { return false };
        let (Some(d), How::Stopped(before)) = (&run.stopped, &self.broke.how) else { return false };
        if !fails_alike(before, d) || d.span != before.span || run.halted.is_none() {
            return false;
        }
        self.broke.how = How::Stopped(d.clone());
        run.lets_go();
        self.best = Runs::One(run);
        true
    }

    /// Makes this case and keeps it, up to where it breaks the law, when it does so the same way.
    fn keep(&mut self, script: &Script) -> bool {
        if self.stops {
            return self.keep_stopped(script);
        }
        let Ok(runs) = Runs::replay(self.ctx, self.law, script) else { return false };
        let Some(found) = judge(self.ctx, self.law, &runs.places(), self.others) else { return false };
        if !found.how.is_like(&self.broke.how) || never_allowed(self.law, &runs, &found) {
            return false;
        }
        (self.best, self.broke) = (runs.cut(found.at), found);
        true
    }

    fn spend(&mut self) -> bool {
        let left = self.budget > 0;
        self.budget = self.budget.saturating_sub(1);
        left
    }

    /// Where faults are planned: none of them, then one call less, then only the first.
    fn fewer_faults(&mut self) -> bool {
        let script = self.script();
        let Some(plan) = script.faults.filter(|plan| *plan != Planned::NOTHING) else { return false };
        let sooner = plan.from.checked_sub(1).map(|from| Planned { from, ..plan });
        let one = plan.on.then_some(Planned { on: false, ..plan });
        let mut fewer = [Some(Planned::NOTHING), one, sooner].into_iter().flatten();
        fewer.any(|faults| self.spend() && self.keep(&Script { faults: Some(faults), ..script.clone() }))
    }

    /// Drop calls and what else happened, that of the traces first, then that before them.
    fn drop_calls(&mut self) -> bool {
        let mut changed = false;
        let mut i = 0;
        while i < self.script().turns.len() && self.spend() {
            let mut script = self.script();
            script.turns.remove(i);
            if self.keep(&script) { changed = true } else { i += 1 }
        }
        i = 0;
        while i < self.script().prefix.len() && self.spend() {
            let mut script = self.script();
            script.prefix.remove(i);
            if self.keep(&script) { changed = true } else { i += 1 }
        }
        changed
    }

    /// Where both runs make a choice: the same one in both, else one of them alone.
    fn join(&mut self) -> bool {
        let mut changed = false;
        for i in 0..self.script().turns.len() {
            // One that got shorter no longer has the turn.
            let Some(Turn { first: Some(a), second: Some(b) }) = self.script().turns.get(i).cloned() else {
                continue;
            };
            let alike = if a == b { vec![] } else { vec![Turn::both(a.clone()), Turn::both(b.clone())] };
            let alone = [Turn { first: Some(a), second: None }, Turn { first: None, second: Some(b) }];
            changed |= alike.into_iter().chain(alone).any(|turn| {
                let mut script = self.script();
                script.turns[i] = turn;
                self.spend() && self.keep(&script)
            });
        }
        changed
    }

    /// What a rule of another module calls, in its place: where the entry of an app only passes on to a rule, that one is what
    /// the law is about. All of them, else one alone.
    fn pass_on(&mut self) -> bool {
        let Runs::One(run) = &self.best else { return false };
        let (p, home) = (self.ctx.prog, self.law.decl.info.module);
        let is_named = |r: RuleId| p.name_in(home, DeclRef::Rule(r)).is_some();
        let mut called = run.before.choices().iter().chain(run.after.choices()).filter_map(|c| c.call()?.rule());
        if self.stops || called.all(is_named) {
            return false;
        }
        let Some(heard) = run.listened(self.ctx, &self.law.moves) else { return false };
        let moves = &self.law.moves;
        let is_drawn = |c: &Choice| {
            c.call().and_then(|e| e.rule()).is_none_or(|r| moves.calls.contains(&r) || moves.prefix.contains(&r))
        };
        // Each choice, whether it leads to the start, and what can stand for it.
        let of = |part: &Part, leads: bool| -> Vec<(bool, Choice, Vec<Choice>)> {
            let choices = part.choices().iter().cloned().zip(part.passed_on(is_named));
            choices.map(|(choice, calls)| (leads, choice, calls)).collect()
        };
        let all = [of(&heard.before, true), of(&heard.after, false)].concat();
        let is_other = |(_, choice, calls): &(bool, Choice, Vec<Choice>)| {
            calls[..] != [choice.clone()] && calls.iter().all(is_drawn)
        };
        let others: Vec<usize> = (0..).zip(&all).filter(|(_, x)| is_other(x)).map(|(i, _)| i).collect();
        let alone = others.iter().map(|i| vec![*i]).filter(|_| others.len() > 1);
        let picks: Vec<Vec<usize>> =
            std::iter::once(others.clone()).filter(|all| !all.is_empty()).chain(alone).collect();
        picks.into_iter().any(|pick| {
            let made = |leads: bool| {
                let here = all.iter().enumerate().filter(move |(_, x)| x.0 == leads);
                here.flat_map(
                    |(i, (_, choice, calls))| if pick.contains(&i) { calls.clone() } else { vec![choice.clone()] },
                )
            };
            let turns = made(false).map(|c| Turn { first: Some(c), second: None }).collect();
            let script = Script { prefix: made(true).collect(), turns, ..self.script() };
            self.spend() && self.keep(&script)
        })
    }

    /// A smaller start world, when it was drawn, that is still lawful. A state that can be as the program begins is so:
    /// what differs then is what the law breaks on, and where nothing does, no reader has to ask how one gets there.
    fn shrink_start(&mut self) -> bool {
        let mut changed = false;
        while self.shrink_state() {
            changed = true;
        }
        changed
    }

    fn shrink_state(&mut self) -> bool {
        let script = self.script();
        let Start::Drawn(start) = &script.start else { return false };
        for (i, state) in self.ctx.prog.states.iter().enumerate() {
            let begins = self.begins.get(i);
            if begins == Some(&start.states[i]) {
                continue;
            }
            for c in begins.cloned().into_iter().chain(candidates(&start.states[i], self.ctx.fits.tables())) {
                if !self.spend() {
                    return false;
                }
                if !self.is_of(&c, &state.ty) {
                    continue;
                }
                let mut world = start.clone();
                world.states[i] = c;
                let lawful = !matches!(
                    admits(self.ctx, &self.law.starts_under, Some(self.law.id), &world, &mut Rng::new(0)),
                    Ok(Admitted::No(_)) | Err(_)
                );
                if lawful && self.keep(&Script { start: Start::Drawn(world), ..script.clone() }) {
                    return true;
                }
            }
        }
        false
    }

    /// Smaller arguments, one at a time, and what waits in the order it was asked for.
    fn shrink_arguments(&mut self) -> bool {
        let mut changed = false;
        let mut i = 0;
        // Each time as many as there are by now: a run that got shorter has fewer.
        while let Some(slot) = self.script().slots().get(i).copied() {
            i += 1;
            let Some(choice) = self.script().at(slot).cloned() else { continue };
            changed |= self.shrink_registers(slot);
            match choice.next {
                Next::Call(event) => {
                    let params = event.rule().map_or(&[][..], |r| &self.ctx.prog.rule(r).params);
                    // Another value than the one that is owned would be nobody's.
                    for (a, p) in params.iter().enumerate().filter(|(_, p)| p.mode != Mode::Own) {
                        changed |= self.shrink_argument(slot, a, &p.ty);
                    }
                }
                Next::Ready(n @ 1..) => changed |= self.shrink_place(slot, n, Next::Ready),
                Next::Again(n @ 1..) => changed |= self.shrink_place(slot, n, Next::Again),
                Next::Due(n @ 1..) => changed |= self.shrink_place(slot, n, Next::Due),
                Next::Advance(by) => changed |= self.shrink_advance(slot, by),
                Next::Ready(0) | Next::Again(0) | Next::Due(0) | Next::Crash => {}
            }
        }
        changed
    }

    /// Fewer registers that a device changed before it, and smaller values in them.
    fn shrink_registers(&mut self, slot: Slot) -> bool {
        let (mut changed, mut at) = (false, 0);
        while let Some((_, _, v)) = self.script().at(slot).and_then(|c| c.registers.get(at)).cloned() {
            let fewer = self.spend() && self.change(slot, |c| _ = c.registers.remove(at));
            let smaller = candidates(&v, self.ctx.fits.tables());
            let mut set = |v| self.spend() && self.change(slot, |c| c.registers[at].2 = v);
            let made = fewer || smaller.into_iter().any(&mut set);
            changed |= made;
            at += usize::from(!made);
        }
        changed
    }

    /// One that waits before the `n`-th: what stands behind it can go then.
    fn shrink_place(&mut self, slot: Slot, n: u32, next: fn(u32) -> Next) -> bool {
        [0, n / 2, n - 1].into_iter().any(|n| self.spend() && self.replace(slot, next(n)))
    }

    /// Only the first thing that is due, or less time: a length that the program names, or half of it.
    fn shrink_advance(&mut self, slot: Slot, by: i128) -> bool {
        let shorter = self.ctx.durations().iter().copied().chain([1, by / 2]).filter(|d| (1..by).contains(d));
        let mut shorter: Vec<i128> = shorter.collect();
        shorter.sort_unstable();
        let shorter = shorter.into_iter().map(Next::Advance);
        std::iter::once(Next::Due(0)).chain(shorter).any(|c| self.spend() && self.replace(slot, c))
    }

    fn shrink_argument(&mut self, slot: Slot, a: usize, ty: &Ty) -> bool {
        // A run that got shorter no longer has the call.
        let Some(event) = self.script().at(slot).and_then(|c| c.call().cloned()) else { return false };
        // What stands there now may be another call.
        let Some(arg) = event.args.get(a) else { return false };
        for c in candidates(arg, self.ctx.fits.tables()) {
            if !self.spend() {
                return false;
            }
            if !self.is_of(&c, ty) {
                continue;
            }
            let mut args = event.args.clone();
            args[a] = c;
            if self.replace(slot, Next::Call(Rc::new(Event { source: event.source, args }))) {
                return true;
            }
        }
        false
    }

    fn replace(&mut self, slot: Slot, by: Next) -> bool {
        self.change(slot, |c| c.next = by)
    }

    fn change(&mut self, slot: Slot, change: impl FnOnce(&mut Choice)) -> bool {
        self.script().with(slot, change).is_some_and(|script| self.keep(&script))
    }

    /// Whether the value is one of the type.
    fn is_of(&self, v: &Value, ty: &Ty) -> bool {
        self.ctx.interp().is_ok_and(|mut it| matches!(it.conform_whole(v, ty), Ok(None)))
    }
}
