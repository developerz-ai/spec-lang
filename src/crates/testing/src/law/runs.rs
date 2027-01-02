//! What a law is judged on: a run, or two that begin in one world.

use super::Law;
use crate::counterexample::{BrokenPair, BrokenTrace, Counterexample};
use crate::lasted::lasted;
use crate::scenario::Ctx;
use crate::trace::{Choice, Pair, Start, TraceRun, Turn, as_far_as_it_goes, replay};
use spec_lang_diag::Diag;
use spec_lang_engine::machine::faults::Planned;
use spec_lang_engine::{Trace, Value};
use std::rc::Rc;

#[derive(Clone, Debug)]
pub(super) enum Runs {
    One(TraceRun),
    Two(Box<Pair>),
}

/// What makes runs, to make them again: how they begin, what leads to their start, and the turns from there.
#[derive(Clone, Debug)]
pub(super) struct Script {
    pub(super) start: Start,
    pub(super) seed: u64,
    pub(super) faults: Option<Planned>,
    pub(super) prefix: Vec<Choice>,
    pub(super) turns: Vec<Turn>,
}

impl Script {
    /// What the first run does, after its start.
    fn of_the_first(&self) -> Vec<Choice> {
        self.turns.iter().filter_map(|t| t.first.clone()).collect()
    }

    /// The run of a law that is about one, which may stop on its way.
    pub(super) fn as_far_as_it_goes(&self, ctx: &Ctx<'_>, law: &Law<'_>) -> Result<TraceRun, Diag> {
        let Script { start, seed, faults, prefix, .. } = self;
        as_far_as_it_goes(ctx, &law.moves, start, *seed, *faults, prefix, &self.of_the_first())
    }
}

/// The places where a law is asked about its runs, one after the other: each prefix of a trace, or two as far as they
/// had come after each turn.
pub(super) struct Places {
    traces: Vec<Trace>,
    /// How many steps each trace has at each place.
    ends: Vec<Vec<usize>>,
    /// How many places come before two traces part. What the law says there it says of one run beside itself.
    pub(super) parted: usize,
}

impl Runs {
    /// `script` again, as many runs as `law` compares.
    pub(super) fn replay(ctx: &Ctx<'_>, law: &Law<'_>, script: &Script) -> Result<Runs, Diag> {
        let Script { start, seed, faults, prefix, turns } = script;
        if law.decl.is_of_pairs() {
            let pair = Pair::replay(ctx, &law.moves, start, *seed, prefix, turns)?;
            return Ok(Runs::Two(Box::new(pair)));
        }
        replay(ctx, &law.moves, start, *seed, *faults, prefix, &script.of_the_first()).map(Runs::One)
    }

    /// The run that was drawn by itself. It knows the start, and what led there.
    pub(super) fn first(&self) -> &TraceRun {
        match self {
            Runs::One(run) => run,
            Runs::Two(pair) => &pair.first,
        }
    }

    pub(super) fn all(&self) -> impl Iterator<Item = &TraceRun> {
        let second = if let Runs::Two(pair) = self { Some(&pair.second) } else { None };
        std::iter::once(self.first()).chain(second)
    }

    pub(super) fn script(&self) -> Script {
        let TraceRun { start, seed, faults, before, .. } = self.first();
        let prefix = before.choices().to_vec();
        Script { start: start.clone(), seed: *seed, faults: *faults, prefix, turns: self.turns() }
    }

    fn turns(&self) -> Vec<Turn> {
        match self {
            Runs::One(run) => {
                run.after.choices().iter().map(|c| Turn { first: Some(c.clone()), second: None }).collect()
            }
            Runs::Two(pair) => pair.turns().to_vec(),
        }
    }

    /// How many calls they show.
    pub(super) fn size(&self) -> usize {
        self.first().prefix.len() + self.all().map(|run| run.steps.len()).sum::<usize>()
    }

    /// The steps of the longest.
    pub(super) fn steps(&self) -> usize {
        self.all().map(|run| run.steps.len()).max().unwrap_or(0)
    }

    /// The time that passed in the one where it is the most.
    pub(super) fn lasted(&self) -> i128 {
        self.all().map(lasted).max().unwrap_or(0)
    }

    /// Why one of them went no further.
    pub(super) fn stopped(&self) -> Option<&Diag> {
        self.all().find_map(|run| run.stopped.as_ref())
    }

    pub(super) fn places(&self) -> Places {
        match self {
            Runs::One(run) => {
                Places { traces: vec![run.trace()], ends: (0..=run.steps.len()).map(|n| vec![n]).collect(), parted: 0 }
            }
            Runs::Two(pair) => {
                let ends = pair.ends().map(|[a, b]| vec![a.steps, b.steps]).collect();
                Places { traces: pair.traces().into(), ends, parted: pair.parted() + 1 }
            }
        }
    }

    /// What breaks a law at a place, for whoever keeps it.
    pub(super) fn case(&self, others: Vec<(String, Value)>, broke_at: usize) -> Counterexample {
        let Script { start, seed, faults, prefix, turns } = self.script();
        match self {
            Runs::One(run) => {
                let steps = run.after.choices().to_vec();
                Counterexample::Trace(BrokenTrace { start, seed, faults, prefix, steps, others, broke_at })
            }
            Runs::Two(_) => Counterexample::Pair(BrokenPair { start, seed, prefix, turns, others, broke_at }),
        }
    }

    /// As far as they had come at a place.
    pub(super) fn cut(self, at: usize) -> Runs {
        match self {
            Runs::One(run) => Runs::One(run.cut(at)),
            Runs::Two(pair) => Runs::Two(Box::new(pair.cut(at))),
        }
    }
}

impl Places {
    /// The number of the last one; the first is 0, the start.
    pub(super) fn last(&self) -> usize {
        self.ends.len() - 1
    }

    /// The traces at a place, in the order the law names them.
    pub(super) fn at(&self, at: usize) -> Vec<Value> {
        let prefix = |(trace, n): (&Trace, &usize)| {
            let (steps, states) = (trace.steps[..*n].to_vec(), trace.states[..=*n].to_vec());
            Value::Trace(Rc::new(Trace { steps, states, tail: trace.tail.clone() }))
        };
        self.traces.iter().zip(&self.ends[at]).map(prefix).collect()
    }
}
