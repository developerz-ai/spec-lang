//! The time of a world. It moves only when a test says so, or a trace, and then everything that falls due happens on the
//! way (card, Rules and effects).

use super::StepRecord;
use super::policy::Timers;
use crate::error::{Halt, Halted};
use crate::interp::Interp;
use crate::value::Value;
use crate::world::RunKey;
use spec_lang_diag::{Diag, Severity};
use spec_lang_ir::{EngineOp, RuleId, RuleKind, Timer};
use spec_lang_syntax::Span;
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
    /// A run whose backoff is over: it may go on.
    Run(RunKey),
}

impl Waits {
    /// The rule or the task it is about.
    pub fn rule(&self) -> RuleId {
        match self {
            Waits::Timer(rule, _) => *rule,
            Waits::Run(run) => run.task,
        }
    }
}

/// Several things were due together, and one of them came first: in a trace any may ([`super::policy::Policy::ties`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tie {
    pub at: i128,
    pub first: RuleId,
    pub others: Vec<RuleId>,
}

/// A timer: its rule and its place among the triggers of the rule.
type Timed<'p> = (RuleId, u32, &'p Timer);

impl<'p> Interp<'p> {
    /// `clock.now`, `clock.at(t)`, `clock.advance(d)`.
    pub(crate) fn clock(&mut self, op: EngineOp, args: Vec<Value>, span: Span) -> Halted<Value> {
        let no = |what: &str| Err(Diag::error("E-CLAIM", span, what).into());
        match (op, args.as_slice()) {
            (EngineOp::ClockNow, _) => return Ok(Value::Time(self.world.now)),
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
    /// Where the policy says how much may fall due, time stands still at the last of it.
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
            if left == 0 {
                return Ok(());
            }
            left -= 1;
            let n = u32::try_from(due.len()).unwrap_or(u32::MAX);
            let which = if self.machine.policy.ties { self.machine.picks.pick(n) } else { 0 };
            self.fall_due(&due, which as usize)?;
            self.settle()?;
        }
        self.world.now = target;
        Ok(())
    }

    /// What is due next: all that has the least time, in the order of the source.
    pub fn due(&mut self) -> Halted<Vec<Due>> {
        let timers = self.timers();
        self.first_of(&timers)
    }

    /// `tasks.drain()`: everything that runs goes on to its end, and the clock moves to where the next one wakes. The
    /// timers that it jumps over are gone.
    pub(super) fn drain(&mut self) -> Halted<()> {
        self.settle()?;
        loop {
            let due = self.first_of(&[])?;
            if !self.fall_due(&due, 0)? {
                break;
            }
            self.settle()?;
        }
        self.forget_timers();
        Ok(())
    }

    /// The `n`-th of [`Self::due`] happens, and nothing it causes. `false`: there are not that many.
    pub fn run_due(&mut self, n: usize) -> Halted<bool> {
        let due = self.due()?;
        self.fall_due(&due, n)
    }

    /// Whether nothing is still to come but timers, each of them one that `is_idle`, by its rule and its place there.
    pub fn only_rings(&self, is_idle: impl Fn(RuleId, u32) -> bool) -> bool {
        let sleeps = self.world.flight.runs.values().any(|run| run.due.is_some());
        !sleeps && self.timers().iter().all(|(rule, n, _)| is_idle(*rule, *n))
    }

    /// The timers that fire here, in the order of the source.
    fn timers(&self) -> Vec<Timed<'p>> {
        let mut all = self.prog.timers();
        if let Timers::Only(rules) = &self.machine.policy.timers {
            all.retain(|(rule, ..)| rules.contains(rule));
        }
        all
    }

    fn first_of(&mut self, timers: &[Timed<'p>]) -> Halted<Vec<Due>> {
        let mut first: Vec<Due> = Vec::new();
        for (rule, i, timer) in timers {
            let at = match self.world.flight.timers.get(&(*rule, *i)) {
                Some(at) => *at,
                None => self.set_timer(*rule, *i, timer, self.world.now)?,
            };
            if first.first().is_some_and(|d| at < d.at) {
                first.clear();
            }
            if first.first().is_none_or(|d| at == d.at) {
                first.push(Due { at, what: Waits::Timer(*rule, *i) });
            }
        }
        let asleep = self.world.flight.runs.iter().filter_map(|(key, run)| Some((run.due?, run.seq, key)));
        let least = asleep.clone().map(|(at, ..)| at).chain(first.first().map(|d| d.at)).min();
        first.retain(|d| Some(d.at) == least);
        let mut woken: Vec<(u64, Due)> = asleep
            .filter(|(at, ..)| Some(*at) == least)
            .map(|(at, seq, key)| (seq, Due { at, what: Waits::Run(key.clone()) }))
            .collect();
        woken.sort_by_key(|(seq, _)| *seq);
        first.extend(woken.into_iter().map(|(_, due)| due));
        // Of one task its timers come before its runs: the order is kept where the place is one.
        first.sort_by_key(|d| {
            let info = &self.prog.rule(d.what.rule()).info;
            (info.module, info.span.lo)
        });
        Ok(first)
    }

    /// The timer is due next at its first time after `after`.
    fn set_timer(&mut self, rule: RuleId, i: u32, timer: &'p Timer, after: i128) -> Halted<i128> {
        let mut args = vec![Some(Value::Time(after))];
        for a in &timer.args {
            args.push(Some(self.eval_closed(a)?));
        }
        let next = self.prog.func(timer.next);
        let at = match self.call_fn(timer.next, &[], args)? {
            Value::Time(at) if at > after => at,
            other => {
                let [got, after] = [other, Value::Time(after)].map(|t| crate::display::show(self.prog, &t));
                let what = format!("`{}` gave {got} as the next time after {after}: it is not later", next.info.name);
                return Err(Diag::error("E-RUNTIME", next.info.name_span, what).into());
            }
        };
        Rc::make_mut(&mut self.world.flight).timers.insert((rule, i), at);
        Ok(at)
    }

    /// The `n`-th of what is due happens now, or at its time when that is still ahead. A rule that refuses is not called
    /// again before the timer is due next. `false`: there are not that many.
    fn fall_due(&mut self, all: &[Due], n: usize) -> Halted<bool> {
        let Some(due) = all.get(n) else { return Ok(false) };
        self.world.now = self.world.now.max(due.at);
        if self.machine.policy.ties && all.len() > 1 {
            let others = all.iter().enumerate().filter(|(i, _)| *i != n);
            let others = others.map(|(_, due)| due.what.rule()).collect();
            self.machine.ties.push(Tie { at: due.at, first: due.what.rule(), others });
        }
        let (rule, i) = match &due.what {
            Waits::Timer(rule, i) => (*rule, *i),
            Waits::Run(key) => {
                if let Some(run) = Rc::make_mut(&mut self.world.flight).runs.get_mut(key) {
                    run.due = None;
                }
                return Ok(true);
            }
        };
        if let Some((_, _, timer)) = self.prog.timers().into_iter().find(|(r, j, _)| (*r, *j) == (rule, i)) {
            self.set_timer(rule, i, timer, due.at)?;
        }
        let noted = self.machine.log.as_ref().map(Vec::len);
        let under_way = self.under_way();
        self.call_by_itself(rule, vec![None; self.prog.rule(rule).params.len()])?;
        // A timer that finds nothing to do is no step: five minutes of `every(1s)` would be 300 of nothing. One whose rule
        // changes no state and makes something else run has done something.
        if self.prog.rule(rule).kind == RuleKind::Rule
            && self.under_way() == under_way
            && let (Some(noted), Some(log)) = (noted, &mut self.machine.log)
            && log.len() > noted
            && log.last().is_some_and(StepRecord::is_nothing)
        {
            log.pop();
        }
        Ok(true)
    }
}
