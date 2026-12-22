//! The world: all that a rule commits or rolls back. Cloning shares structure.

use crate::value::{Failure, Value};
use spec_lang_ir::{EventId, RuleId, TypeId};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::rc::Rc;

/// Two worlds are equal, and ordered, by `states`, `live` and `devices`: what is under way and the time are how they
/// came to be.
#[derive(Clone, Debug, Default)]
pub struct World {
    /// Indexed by `StateId`.
    pub states: Vec<Value>,
    /// Since the world began, in nanoseconds.
    pub now: i128,
    pub flight: Rc<Flight>,
    /// The values of each owned type that nobody has consumed, ascending; equal ones each count.
    pub live: Rc<BTreeMap<TypeId, Vec<Value>>>,
    /// The registers, by device, by field.
    pub devices: Rc<Vec<Vec<Value>>>,
}

impl World {
    /// A world that begins with these states.
    pub fn new(states: Vec<Value>) -> World {
        World { states, ..World::default() }
    }
}

impl Ord for World {
    fn cmp(&self, other: &Self) -> Ordering {
        (&self.states, &self.live, &self.devices).cmp(&(&other.states, &other.live, &other.devices))
    }
}

impl PartialOrd for World {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for World {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for World {}

/// What is under way between two commits, and what the operations of core count on.
#[derive(Clone, Debug, Default)]
pub struct Flight {
    /// Commits so far of rules that were called from outside.
    pub commits: u64,
    /// In the order they were asked for.
    pub queue: Vec<Item>,
    /// The last delivery of each lane, while it may come once more ([`crate::machine::policy::Policy::again`]).
    pub again: Vec<Item>,
    /// When each `@on(every(d))` is due next, by its rule and its place among the triggers of it. One that is missing:
    /// at its first time after `now`.
    pub timers: BTreeMap<(RuleId, u32), i128>,
    pub runs: BTreeMap<RunKey, Run>,
    /// First replies of `@idempotent` rules, by rule and key.
    pub replies: BTreeMap<(RuleId, Value), Stored>,
    /// Since when each place of a flow has its variant.
    pub entered: BTreeMap<FlowPlace, i128>,
    /// The runs that failed their last try, in the order they ended.
    pub dead: Vec<RunKey>,
    pub drawn: Drawn,
}

/// How far each source of fresh values has got. The next value is a function of it and of the seed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Drawn {
    pub seed: u64,
    /// `random.token()` and `random.int(r)`.
    pub entropy: u64,
    /// `Id.fresh()`.
    pub ids: u64,
    /// Starts of tasks without a key.
    pub starts: u64,
}

/// A delivery or a start that waits.
#[derive(Clone, Debug)]
pub struct Item {
    /// The commit that asked for it.
    pub commit: u64,
    pub to: RuleId,
    /// Of the event, in the order of its parameters.
    pub args: Rc<Vec<Value>>,
    pub cause: Cause,
}

impl Item {
    /// What one commit asked of one listener stays in its order: that is a lane. Lanes overtake each other.
    pub fn lane(&self) -> (u64, RuleId) {
        (self.commit, self.to)
    }
}

#[derive(Clone, Debug)]
pub enum Cause {
    /// A listener of this event.
    Event(EventId),
    /// `task.start(..)`.
    Start,
    /// The rule a task names for a run that failed its last try.
    Exhausted(RunKey),
}

/// A run of a task.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RunKey {
    pub task: RuleId,
    pub id: RunId,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RunId {
    /// By the task's `@idempotent` key: a second start with it is the same run.
    Keyed(Value),
    Fresh(u64),
}

#[derive(Clone, Debug)]
pub struct Run {
    /// Its place among the starts.
    pub seq: u64,
    pub args: Rc<Vec<Value>>,
    /// Which try this is, from 1.
    pub attempt: u32,
    pub began: i128,
    /// When it may go on.
    pub due: i128,
    pub journal: Rc<Journal>,
    pub state: RunState,
}

#[derive(Clone, Debug)]
pub enum RunState {
    Live,
    Ended(Rc<Failure>),
    Done(Value),
}

/// The steps that are done. A run that starts over takes their results from here.
pub type Journal = BTreeMap<StepPath, Entry>;

#[derive(Clone, Debug)]
pub enum Entry {
    Done(Value),
    Failed(Rc<Failure>),
}

/// The number of a step, then branch and number inside each `all` and `race` around it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct StepPath(pub Vec<u32>);

/// The first call of an `@idempotent` rule with a key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stored {
    pub args: Rc<Vec<Value>>,
    pub reply: Value,
}

/// A place that a flow is about: `status` of `orders[3]`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FlowPlace {
    /// Which way of [`spec_lang_ir::Program::stands`]: the flow, the state, and the way to the record.
    pub stand: u32,
    /// The keys of the maps on the way.
    pub path: Vec<Value>,
}
