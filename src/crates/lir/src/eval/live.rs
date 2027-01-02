//! `eventually` and `within`: what a trace must still reach, and what comes after its last step (`README.md`, The fair
//! end).

use super::kernel::Traced;
use super::machine::{Env, Halt, Halted, Machine, runtime};
use super::run::{Ctx, halt_diag};
use super::trace::TraceRun;
use super::value::{Tail, Trace, Value, World};
use crate::node::Expr;
use crate::program::{Fall, Law};
use spec_lang_diag::Diag;
use spec_lang_syntax::Span;
use std::collections::BTreeSet;
use std::rc::Rc;

/// How many things may fall due, and how much may run after each of them, before nobody looks any longer.
const WATCHED: u32 = 1000;
/// The same where the law says for how long it asks: that may be an hour of a timer that rings every second.
const WATCHED_FOR_A_TIME: u32 = 10_000;

impl<'l> TraceRun<'l> {
    /// Watches what comes after the last step, where the law asks for it. A run that stops on the way says why, as one
    /// that stops in the trace does.
    pub(super) fn look_ahead(&mut self, ctx: &Ctx<'l>, m: &mut Machine<'l>, law: &'l Law) {
        if !law.ahead || self.stopped.is_some() {
            return;
        }
        // Whatever goes wrong in the trace goes wrong no more, and nothing is drawn.
        m.around.traced = Some(Traced { fires: law.fires.clone(), ..Traced::default() });
        let horizon = law.horizon.map(|d| m.now().saturating_add(d));
        match m.fair_end(self.steps.len(), horizon) {
            Ok(tail) => self.tail = tail,
            Err(h) => {
                let d = halt_diag(h, ctx.lir);
                self.stopped = Some(d.with_note("in what comes after the trace, when nobody calls any more"));
            }
        }
    }
}

impl<'l> Machine<'l> {
    /// What comes after the last of `steps` steps. `horizon`: a time that no question goes beyond. Each thing that falls
    /// due is a choice of its own in what its steps may hold.
    fn fair_end(&mut self, steps: usize, horizon: Option<i128>) -> Halted<'l, Tail<'l>> {
        let mut tail = Tail::default();
        let mut last = self.seen();
        self.only_watches();
        // The timers that rang since something changed, and changed nothing.
        let mut idle = BTreeSet::new();
        for _ in 0..horizon.map_or(WATCHED, |_| WATCHED_FOR_A_TIME) {
            for _ in 0..WATCHED {
                let Some(first) = self.ready()?.first().cloned() else { break };
                self.perform(&first)?;
                self.steps_fit()?;
            }
            if self.watched(&mut tail, &mut last, steps) {
                idle.clear();
            }
            if !self.ready()?.is_empty() {
                break;
            }
            let due = self.falls()?;
            let timers = self.kernel().map_or(&[][..], |k| &k.timers);
            let is_idle = |f: &Fall| matches!(f, Fall::Timer(i) if idle.contains(i) && timers[*i as usize].timeless);
            let next = match due.first() {
                Some(next) if !due.iter().all(|(_, f)| is_idle(f)) => *next,
                _ => {
                    tail.rest = true;
                    break;
                }
            };
            tail.end = next.0;
            if horizon.is_some_and(|horizon| next.0 > horizon) {
                break;
            }
            if self.is_watched_enough() {
                tail.full = true;
                break;
            }
            self.chooses();
            self.next_due()?;
            self.steps_fit()?;
            let changed = self.watched(&mut tail, &mut last, steps);
            match next.1 {
                Fall::Timer(i) if !changed && self.ready()?.is_empty() => drop(idle.insert(i)),
                _ => idle.clear(),
            }
        }
        Ok(tail)
    }

    /// The worlds of what happened now, and whether one of them is another than the one before it.
    fn watched(&mut self, tail: &mut Tail<'l>, last: &mut Vec<Value<'l>>, steps: usize) -> bool {
        let mut changed = false;
        for step in self.around.traced.iter_mut().flat_map(|t| std::mem::take(&mut t.log)) {
            changed |= step.world != *last;
            last.clone_from(&step.world);
            let index = steps + tail.worlds.len() + 1;
            tail.worlds.push(Value::World(Rc::new(World { states: step.world, at: step.at, index })));
        }
        changed
    }

    /// Whether `pred` is true of a world from `here` on, no later than `within` after it. What the trace neither shows
    /// nor rules out is [`Halt::Open`].
    pub(super) fn liveness(
        &mut self,
        env: &mut Env<'l>,
        [trace, pred]: [&'l Expr; 2],
        here: Option<&'l Expr>,
        within: Option<&'l Expr>,
        span: Span,
    ) -> Halted<'l, Value<'l>> {
        let Value::Trace(trace) = self.eval(env, trace)? else {
            return Err(runtime(span, "`eventually` and `within` are of a trace"));
        };
        let here = match here.map(|x| self.eval(env, x)).transpose()? {
            None => 0,
            Some(Value::Step(step)) => step.index + 1,
            Some(Value::World(world)) => world.index,
            Some(_) => return Err(runtime(span, "`eventually` and `within` start from a step or a state")),
        };
        let from = match worlds(&trace).nth(here) {
            Some(Value::World(w)) => w.at,
            _ => return Err(runtime(span, "a step that the trace does not have")),
        };
        let until = match within.map(|d| self.eval(env, d)).transpose()? {
            None => None,
            Some(Value::Time(d)) if d >= 0 => Some(from.saturating_add(d)),
            Some(_) => return Err(Diag::error("E-CLAIM", span, "`within` less than nothing").into()),
        };
        let pred = self.eval(env, pred)?;
        for world in worlds(&trace).skip(here) {
            if let (Value::World(w), Some(until)) = (world, until)
                && w.at > until
            {
                return Ok(Value::Bool(false));
            }
            match self.apply(&pred, vec![world.clone()], span)? {
                Value::Bool(false) => {}
                holds => return Ok(holds),
            }
        }
        // All that happens before the end of the tail was seen, and at rest nothing happens any more.
        if trace.tail.rest || until.is_some_and(|until| until < trace.tail.end) {
            return Ok(Value::Bool(false));
        }
        Err(Halt::Open)
    }
}

/// Every world of a trace, those behind its last step too.
fn worlds<'a, 'l>(trace: &'a Trace<'l>) -> impl Iterator<Item = &'a Value<'l>> {
    trace.states.iter().chain(&trace.tail.worlds)
}
