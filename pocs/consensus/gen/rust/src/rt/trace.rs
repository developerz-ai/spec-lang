//! What a law reads: a trace of steps, each with its call, its reply and the world on both sides of it.

use super::{Failure, Show};

/// A step's reply: the rule's value or its refusal.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reply<O> {
    Ok(O),
    Err(Failure),
}

impl<O> From<Result<O, Failure>> for Reply<O> {
    fn from(r: Result<O, Failure>) -> Self {
        match r {
            Ok(v) => Reply::Ok(v),
            Err(f) => Reply::Err(f),
        }
    }
}

impl<O: Show> Show for Reply<O> {
    fn show(&self) -> String {
        match self {
            Reply::Ok(v) => format!("Ok({})", v.show()),
            Reply::Err(f) => format!("Err({})", f.show()),
        }
    }
}

/// One step of a trace. A refused step has `before == after`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Step<E, O, W> {
    pub event: E,
    pub reply: Reply<O>,
    pub before: W,
    pub after: W,
}

/// A trace: its steps, and the start world then the world after each step.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Trace<E, O, W> {
    pub steps: Vec<Step<E, O, W>>,
    pub states: Vec<W>,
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
