//! What a law reads: a trace of steps, each with its call, its reply and the world on both sides of it.

use super::{Failure, Int, Show};

/// A step's reply: the rule's value or its refusal.
pub type Reply<O> = Result<O, Failure>;

/// One step of a trace. A refused step has `before == after`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Step<E, O, W> {
    pub event: E,
    pub reply: Reply<O>,
    pub before: W,
    pub after: W,
    /// The nanoseconds since the world began; 0 where nothing asks for the time.
    pub at: Int,
}

/// A trace: its steps, and the start world then the world after each step.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Trace<E, O, W> {
    pub steps: Vec<Step<E, O, W>>,
    pub states: Vec<W>,
}

impl<E, O, W> Trace<E, O, W> {
    pub fn none() -> Self {
        Trace { steps: Vec::new(), states: Vec::new() }
    }
}

impl<E: Show, O: Show, W> Show for Step<E, O, W> {
    fn show(&self) -> String {
        format!("{} -> {}", self.event.show(), self.reply.show())
    }
}

impl<E, O, W> Show for Trace<E, O, W> {
    fn show(&self) -> String {
        format!("<trace of {} steps>", self.steps.len())
    }
}
