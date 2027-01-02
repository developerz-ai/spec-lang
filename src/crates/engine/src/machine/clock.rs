//! The time of a world. It moves only when a test says so, or a trace, and then everything that falls due happens on the
//! way (card, Rules and effects).

use super::StepRecord;
use super::follows::Follows;
use super::policy::Timers;
use crate::error::{Halt, Halted};
use crate::interp::Interp;
use crate::value::{Event, Value};
use crate::world::{FlowPlace, Run, RunKey};
use spec_lang_diag::{Diag, Severity};
use spec_lang_ir::{EngineOp, ModuleId, RuleId, RuleKind, Timer};
use spec_lang_syntax::Span;
use spec_lang_world::ring;

use std::rc::Rc;

/// Something that happens by itself, and when.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Due {
    pub at: i128,
    pub what: Waits,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Waits {
    /// The rule of a timer, by its place among the triggers of the rule; of a task, its start.
    Timer(RuleId, u32),
    /// A run whose backoff is over, or the `timeout` around what it waits for: it may go on.
    Run(RunKey),
    /// A record that takes an edge of its flow by itself, by the place of the edge among those of the flow.
    Deadline(FlowPlace, u32),
}

/// Several things were due together, and one of them came first: in a trace any may ([`super::policy::Policy::ties`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tie {
    pub at: i128,
    pub first: Waits,
    pub others: Vec<Waits>,
}

/// A timer: its rule and its place among the triggers of the rule.
pub(super) type Timed<'p> = (RuleId, u32, &'p Timer);

impl<'p> Interp<'p> {
    /// `clock.now`, `clock.at(t)`, `clock.advance(d)`.
    pub(crate) fn clock(&mut self, op: EngineOp, args: Vec<Value>, span: Span) -> Halted<Value> {
        let no = |what: &str| Err(Diag::error("E-CLAIM", span, what).into());
        match (op, args.as_slice()) {
            (EngineOp::ClockNow, _) => {
                self.reads_the_clock();
                return Ok(Value::Time(self.world.now));
            }
            (EngineOp::ClockAt, [Value::Time(..0)]) => return no("`clock.at` before the world began"),
            (EngineOp::ClockAt, [Value::Time(t)]) => {
                self.world.now = *t;
                self.forget_timers();
            }
            (EngineOp::ClockAdvance, [Value::Time(..0)]) => return no("`clock.advance` by less than nothing"),
            (EngineOp::ClockAdvance, [Value::Time(d)]) => self.advance(*d)?,
            _ => return Err(Halt::unsupported(span, format!("`{}`", op.symbol()))),
        }
        Ok(Value::Unit)
    }

    /// Each timer is due next at its first time after now: what was jumped over is gone.
    fn forget_timers(&mut self) {
        if !self.world.flight.timers.is_empty() {
            Rc::make_mut(&mut self.world.flight).timers.clear();
        }
    }

    /// Time passes: whatever falls due up to `now + d`, that time included, happens at its time, each with all it causes.
    /// Where the policy says how much may fall due, it is over with the last of that, and time stands still there.
    pub fn advance(&mut self, d: i128) -> Halted<()> {
        let end = || Diag::new(Severity::Error, "E-RUNTIME", "the clock cannot go that far");
        let target = self.world.now.checked_add(d).ok_or_else(end)?;
        let timers = self.timers();
        let mut left = self.machine.policy.most_due.unwrap_or(u32::MAX);
        loop {
            let due = self.first_of(&timers)?;
            if due.first().is_none_or(|first| first.at > target) {
                break;
            }
            let n = u32::try_from(due.len()).unwrap_or(u32::MAX);
            let which = if self.machine.policy.ties { self.machine.picks.pick(n) } else { 0 };
            self.fall_due(&due, which as usize)?;
            self.settle()?;
            left -= 1;
            if left == 0 {
                return Ok(());
            }
        }
        self.world.now = target;
        Ok(())
    }

    /// What is due next: all that has the least time, in the order of the source.
    pub fn due(&mut self) -> Halted<Vec<Due>> {
        let timers = self.timers();
        self.first_of(&timers)
    }

    /// `tasks.drain()`: everything that runs goes on to its end, and the clock moves to where the next one wakes, with
    /// the deadlines on the way. The timers that it jumps over are gone.
    pub(super) fn drain(&mut self) -> Halted<()> {
        let mut call = Follows::default();
        self.settle_after(&mut call)?;
        while self.is_a_run_asleep() {
            let due = self.first_of(&[])?;
            self.counts(&mut call)?;
            self.fall_due(&due, 0)?;
            self.settle_after(&mut call)?;
        }
        self.forget_timers();
        Ok(())
    }

    /// The `n`-th of [`Self::due`] happens, and nothing it causes. `false`: there are not that many.
    pub fn run_due(&mut self, n: usize) -> Halted<bool> {
        let due = self.due()?;
        self.fall_due(&due, n)
    }

    /// Whether a run goes on at a time that is still to come.
    pub fn is_a_run_asleep(&self) -> bool {
        self.world.flight.runs.is_one_asleep()
    }

    /// Whether nothing is still to come but timers, each of them one that `is_idle`, by its rule and its place there.
    pub fn only_rings(&self, is_idle: impl Fn(RuleId, u32) -> bool) -> bool {
        let is_still = !self.is_a_run_asleep() && self.deadlines().is_empty();
        is_still && self.timers().iter().all(|(rule, n, _)| is_idle(*rule, *n))
    }

    /// The timers that fire here, in the order of the source.
    fn timers(&self) -> Vec<Timed<'p>> {
        let fires = |(rule, ..): &&Timed<'p>| match &self.machine.policy.timers {
            Timers::All => true,
            Timers::Only(rules) => rules.contains(rule),
        };
        self.rings.all.iter().filter(fires).copied().collect()
    }

    fn first_of(&mut self, timers: &[Timed<'p>]) -> Halted<Vec<Due>> {
        let mut first: Vec<Due> = Vec::new();
        for (rule, i, timer) in timers {
            let at = match self.world.flight.timers.get(&(*rule, *i)) {
                Some(at) => *at,
                None => self.set_timer(*rule, *i, timer, self.world.now)?,
            };
            first.push(Due { at, what: Waits::Timer(*rule, *i) });
        }
        let asleep = self.world.flight.runs.first_asleep();
        first.extend(asleep.map(|(at, key)| Due { at, what: Waits::Run(key.clone()) }));
        first.extend(self.deadlines());
        let least = first.iter().map(|d| d.at).min();
        first.retain(|d| Some(d.at) == least);
        // Where the place is one the order stays: of a task its timers before its runs, of an edge by its records.
        first.sort_by_key(|d| self.stands_at(&d.what));
        Ok(first)
    }

    /// Where the source says it: the rule, the task or the `@edge`.
    fn stands_at(&self, what: &Waits) -> (ModuleId, u32) {
        let rule = match what {
            Waits::Timer(rule, _) => *rule,
            Waits::Run(run) => run.task,
            Waits::Deadline(place, edge) => {
                return self.edge_of(place, *edge).map_or((ModuleId(0), 0), |(f, e)| (f.info.module, e.span.lo));
            }
        };
        let info = &self.prog.rule(rule).info;
        (info.module, info.span.lo)
    }

    /// The timer is due next at its first time after `after`.
    fn set_timer(&mut self, rule: RuleId, i: u32, timer: &'p Timer, after: i128) -> Halted<i128> {
        let at = self.next_ring((rule, i, after), |it| it.first_after(timer, after))?;
        Rc::make_mut(&mut self.world.flight).timers.insert((rule, i), at);
        Ok(at)
    }

    /// On the way there it is still due then: a `fn` that counts from when it is asked, or that leaves out a time, would ring
    /// at another one wherever it is asked again. Core's own do neither.
    fn first_after(&mut self, timer: &'p Timer, after: i128) -> Halted<i128> {
        let at = self.asked_after(timer, after)?;
        let next = &self.prog.func(timer.next).info;
        if self.prog.is_core(next) {
            return Ok(at);
        }
        let mut other = None;
        let is_own = self.prog.module(next.module).library.is_none();
        for later in ring::again(after, at, is_own) {
            let again = self.asked_after(timer, later)?;
            if again != at {
                other = Some((later, again));
                break;
            }
        }
        let Some((later, again)) = other else { return Ok(at) };
        let [at, after, again, late] =
            [at, after, again, later].map(|t| crate::display::show(self.prog, &Value::Time(t)));
        let what = format!("`{}` gave {at} as the next time after {after}, and {again} after {late}", next.name);
        Err(Diag::error("E-CLAIM-NEXT", next.name_span, what).with_note(ring::ONE_TIME).into())
    }

    fn asked_after(&mut self, timer: &'p Timer, after: i128) -> Halted<i128> {
        let mut args = vec![Some(Value::Time(after))];
        for a in &timer.args {
            args.push(Some(self.eval_closed(a)?));
        }
        let next = self.prog.func(timer.next);
        match self.call_fn(timer.next, &[], args)? {
            Value::Time(at) if at > after => Ok(at),
            other => {
                let [got, after] = [other, Value::Time(after)].map(|t| crate::display::show(self.prog, &t));
                let what = format!("`{}` gave {got} as the next time after {after}: it is not later", next.info.name);
                Err(Diag::error("E-RUNTIME", next.info.name_span, what).into())
            }
        }
    }

    /// The `n`-th of what is due happens now, or at its time when that is still ahead. A rule that refuses is not called
    /// again before the timer is due next. `false`: there are not that many.
    pub(super) fn fall_due(&mut self, all: &[Due], n: usize) -> Halted<bool> {
        let Some(due) = all.get(n) else { return Ok(false) };
        self.world.now = self.world.now.max(due.at);
        if self.machine.policy.ties && all.len() > 1 {
            let others = all.iter().enumerate().filter(|(i, _)| *i != n).map(|(_, d)| d.what.clone()).collect();
            self.machine.ties.push(Tie { at: due.at, first: due.what.clone(), others });
        }
        let (rule, i) = match &due.what {
            Waits::Timer(rule, i) => (*rule, *i),
            Waits::Run(key) => {
                Rc::make_mut(&mut self.world.flight).runs.change(key, Run::wake);
                return Ok(true);
            }
            Waits::Deadline(place, edge) => return self.expire(place, *edge).map(|()| true),
        };
        let timer = self.rings.all.iter().find(|(r, j, _)| (*r, *j) == (rule, i)).copied();
        if let Some((_, _, timer)) = timer {
            self.set_timer(rule, i, timer, due.at)?;
        }
        if self.is_still(rule) {
            return Ok(true);
        }
        let noted = self.machine.log.as_ref().map(Vec::len);
        let under_way = self.under_way();
        self.begins(|| Event::call(rule, Vec::new()));
        self.rings(rule, |it| it.call_by_itself(rule, vec![None; it.prog.rule(rule).params.len()]))?;
        // A timer that finds nothing to do is no step: five minutes of `every(1s)` would be 300 of nothing. One whose rule
        // changes no state and makes something else run has done something.
        if self.prog.rule(rule).kind == RuleKind::Rule
            && self.under_way() == under_way
            && let (Some(noted), Some(log)) = (noted, &mut self.machine.log)
            && log.len() > noted
            && log.last().is_some_and(StepRecord::is_nothing)
        {
            log.pop();
            self.machine.kept.drops_last();
        }
        Ok(true)
    }
}
