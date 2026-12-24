//! What a law reads: a trace of steps, each with its call, its reply and the world on both sides of it.

use super::{Failure, Int, Show};
use std::cmp::Ordering;
use std::ops::Deref;
use std::rc::Rc;

/// A step's reply: the rule's value or its refusal.
pub type Reply<O> = Result<O, Failure>;

/// A world of a trace: what every state held then. Two are equal, and ordered, by that alone. What says when it was is
/// asked of the type, `Moment::at(&w)`, for `w.at` is a state of the program.
#[derive(Debug)]
pub struct Moment<W> {
    world: Rc<W>,
    /// Nanoseconds since the world began.
    at: Int,
    /// Its place among the worlds of its trace; 0 is the start.
    index: usize,
}

impl<W> Moment<W> {
    pub fn new(world: W, at: Int, index: usize) -> Self {
        Moment { world: Rc::new(world), at, index }
    }

    pub fn at(this: &Self) -> Int {
        this.at
    }

    pub fn index(this: &Self) -> usize {
        this.index
    }
}

impl<W> Clone for Moment<W> {
    fn clone(&self) -> Self {
        Moment { world: self.world.clone(), ..*self }
    }
}

impl<W> Deref for Moment<W> {
    type Target = W;

    fn deref(&self) -> &W {
        &self.world
    }
}

impl<W: PartialEq> PartialEq for Moment<W> {
    fn eq(&self, other: &Self) -> bool {
        self.world == other.world
    }
}

impl<W: Eq> Eq for Moment<W> {}

impl<W: PartialOrd> PartialOrd for Moment<W> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        self.world.partial_cmp(&other.world)
    }
}

impl<W: Ord> Ord for Moment<W> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.world.cmp(&other.world)
    }
}

impl<W: Show> Show for Moment<W> {
    fn show(&self) -> String {
        self.world.show()
    }
}

/// One step of a trace. A refused step has `before == after`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Step<E, O, W> {
    pub event: E,
    pub reply: Reply<O>,
    pub before: Moment<W>,
    pub after: Moment<W>,
    /// The nanoseconds since the world began; 0 where nothing asks for the time.
    pub at: Int,
}

/// A trace: its steps, and the start world then the world after each step.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Trace<E, O, W> {
    pub steps: Vec<Step<E, O, W>>,
    pub states: Vec<Moment<W>>,
    pub tail: Tail<W>,
}

/// What comes after the last step of a trace when nobody calls any more and nothing goes wrong. Only `eventually` and
/// `within` see it, so it makes no difference between two traces. The default says that nobody looked.
#[derive(Clone, Debug)]
pub struct Tail<W> {
    /// The world after each thing that happened.
    pub worlds: Vec<Moment<W>>,
    /// All that happens before this time is in `worlds`.
    pub end: Int,
    /// Nothing happens any more that would change anything.
    pub rest: bool,
}

impl<W> Default for Tail<W> {
    fn default() -> Self {
        Tail { worlds: Vec::new(), end: 0, rest: false }
    }
}

impl<W> PartialEq for Tail<W> {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl<W> Eq for Tail<W> {}

impl<W> PartialOrd for Tail<W> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<W> Ord for Tail<W> {
    fn cmp(&self, _: &Self) -> Ordering {
        Ordering::Equal
    }
}

impl<E, O, W> Trace<E, O, W> {
    pub fn none() -> Self {
        Trace { steps: Vec::new(), states: Vec::new(), tail: Tail::default() }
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
