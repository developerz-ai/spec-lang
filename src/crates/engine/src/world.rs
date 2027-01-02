//! The world: all that a rule commits or rolls back. Cloning shares structure.

mod queue;
mod runs;

use crate::value::{Failure, Value};
pub use queue::Queue;
pub use runs::Runs;
use spec_lang_ir::{DeviceId, EventId, RuleId, TypeId};
use spec_lang_world::List;
use spec_lang_world::table::Table;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::rc::Rc;

/// Two worlds are equal, and ordered, by `states`, `live` and `devices`: what is under way, the time and what was written
/// to a device are how they came to be.
#[derive(Clone, Debug, Default)]
pub struct World {
    /// Indexed by `StateId`.
    pub states: Vec<Value>,
    /// Since the world began, in nanoseconds.
    pub now: i128,
    pub flight: Rc<Flight>,
    /// The values of each owned type that nobody has consumed, ascending; equal ones each count. No list is empty.
    pub live: Rc<BTreeMap<TypeId, List<Value>>>,
    /// The registers, by device, by field.
    pub devices: Rc<Vec<Vec<Value>>>,
    /// What devices were told, each write in its order: the device, the field, the value. It is how the world came to
    /// be, and no part of what it is.
    pub written: List<(DeviceId, u32, Value)>,
}

impl World {
    /// A world that begins with these states.
    pub fn new(states: Vec<Value>) -> World {
        World { states, ..World::default() }
    }

    /// A device changes one of its registers, which is no access.
    pub fn put(&mut self, device: DeviceId, field: u32, v: Value) {
        let registers = Rc::make_mut(&mut self.devices);
        if let Some(register) = registers.get_mut(device.index()).and_then(|d| d.get_mut(field as usize)) {
            *register = v;
        }
    }

    /// `v` is owned from now on. An equal one that is owned already stays another.
    pub fn owns(&mut self, ty: TypeId, v: Value) {
        let live = Rc::make_mut(&mut self.live).entry(ty).or_default();
        live.insert(live.partition_point(|x| *x <= v), v);
    }

    /// One owned `v` ends. `false`: there is none.
    pub(crate) fn ends(&mut self, ty: TypeId, v: &Value) -> bool {
        let all = Rc::make_mut(&mut self.live);
        let Some(live) = all.get_mut(&ty) else { return false };
        let at = live.partition_point(|x| x < v);
        if live.get(at) != Some(v) {
            return false;
        }
        live.remove(at);
        if live.is_empty() {
            all.remove(&ty);
        }
        true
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

/// What is under way between two commits, and what the operations of core count on. What grows with a program's calls is in
/// tables that a copy shares, for every rule that writes to it begins with one.
#[derive(Clone, Debug, Default)]
pub struct Flight {
    /// Commits so far of rules that were called from outside.
    pub commits: u64,
    pub queue: Queue,
    /// The last delivery of each lane, while it may come once more ([`crate::machine::policy::Policy::again`]), numbered in
    /// the order they were made.
    pub again: Table<u64, Item>,
    /// When each `@on(every(d))` is due next, by its rule and its place among the triggers of it. One that is missing:
    /// at its first time after `now`.
    pub timers: BTreeMap<(RuleId, u32), i128>,
    pub runs: Runs,
    /// First replies of `@idempotent` rules, by rule and key.
    pub replies: Table<(RuleId, Value), Stored>,
    /// Since when each place has its variant, of a flow with an edge that is taken by itself. One that is missing: since
    /// the world began.
    pub entered: Table<FlowPlace, i128>,
    /// The runs that failed their last try, numbered in the order they ended.
    pub dead: Table<u64, Dead>,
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
    /// Runs of tasks.
    pub starts: u64,
}

/// A delivery, or a call that a run left behind, which waits.
#[derive(Clone, Debug)]
pub struct Item {
    /// The commit that asked for it.
    pub commit: u64,
    pub to: RuleId,
    /// Of the event, in the order of its parameters; of the task, when a run of it asked.
    pub args: Rc<Vec<Value>>,
    pub cause: Cause,
}

impl Flight {
    /// How much a test runs before its next step: every delivery that waits, and every run that does not sleep.
    pub fn ready(&self) -> usize {
        self.queue.len() + self.runs.awake()
    }

    /// `item` was delivered. What its lane has delivered before never comes again after it; it may itself, if `may_repeat`.
    pub(crate) fn delivers(&mut self, item: &Item, may_repeat: bool) {
        let before = self.again.iter().find(|(_, i)| i.lane() == item.lane()).map(|(number, _)| *number);
        if let Some(number) = before {
            self.again.remove(&number);
        }
        if may_repeat {
            let number = self.again.last().map_or(0, |(last, _)| last + 1);
            self.again.insert(number, item.clone());
        }
    }

    /// The `n`-th delivery that may come once more, and it may not any longer.
    pub(crate) fn repeats(&mut self, n: usize) -> Option<Item> {
        let number = *self.again.nth(n)?.0;
        self.again.remove(&number)
    }

    /// A run failed its last try. The number it has among the dead.
    pub(crate) fn dies(&mut self, dead: Dead) -> u64 {
        let number = self.dead.last().map_or(0, |(last, _)| last + 1);
        self.dead.insert(number, dead);
        number
    }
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
    /// The rule a task names for a run that failed its last try: which argument each of its parameters takes.
    Exhausted(Vec<Option<u32>>),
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
    /// By the number of the start.
    Fresh(u64),
}

#[derive(Clone, Debug)]
pub struct Run {
    /// Its place among the starts.
    pub seq: u64,
    /// When it was started: when it fell due, for one that a timer starts.
    pub at: i128,
    pub args: Rc<Vec<Value>>,
    /// Which attempt of its key this is, from 1.
    pub attempt: u32,
    /// Which of its own.
    pub tries: u32,
    /// When this attempt began: at its first turn.
    pub began: Option<i128>,
    /// Until when it sleeps, or waits at most.
    pub due: Option<i128>,
    /// The runs that it called and waits for, when it can do nothing else.
    pub waits_for: Vec<RunKey>,
    /// A call of a test made it: one attempt, and nothing follows a failure.
    pub once: bool,
    /// Its number among the dead, where an earlier run of its key is there.
    pub died: Option<u64>,
    pub journal: Rc<Journal>,
    pub state: RunState,
}

impl Run {
    pub fn new(seq: u64, at: i128, args: Rc<Vec<Value>>, attempt: u32) -> Run {
        let journal = Rc::default();
        let state = RunState::Live;
        Run {
            seq,
            at,
            args,
            attempt,
            tries: 1,
            began: None,
            due: None,
            waits_for: Vec::new(),
            once: false,
            died: None,
            journal,
            state,
        }
    }

    /// It has not ended.
    pub fn lives(&self) -> bool {
        matches!(self.state, RunState::Live)
    }

    /// It may make its next step now.
    pub fn is_awake(&self) -> bool {
        self.lives() && self.due.is_none() && self.waits_for.is_empty()
    }

    /// Its body is looked at again: what it waited for has come, or the time is over.
    pub fn wake(&mut self) {
        self.due = None;
        self.waits_for.clear();
    }
}

#[derive(Clone, Debug)]
pub enum RunState {
    Live,
    Ended(Rc<Failure>),
    Done(Value),
}

/// What an attempt has done. Its body, evaluated again, takes it from here. In tables: a trace keeps the world after each
/// step of a task, and each step writes one entry more.
#[derive(Clone, Debug, Default)]
pub struct Journal {
    pub steps: Table<StepAt, Entry>,
    /// The states that a body read itself, each by its number among those.
    pub looks: Table<StepAt, Value>,
    /// When each `all` and `race` was reached.
    pub began: Table<StepAt, i128>,
    /// The bodies whose guards have said yes: they are asked once.
    pub admitted: Table<BodyNo, ()>,
    /// The bodies inside of the run's own, by the step and the branch that each is.
    bodies: Table<(StepAt, u32), BodyNo>,
}

impl Journal {
    /// The body that is the branch `b` of the step at `at`, where the run was in it.
    pub fn body(&self, at: StepAt, b: u32) -> Option<BodyNo> {
        self.bodies.get(&(at, b)).copied()
    }

    /// The run comes to the branch `b` of the step at `at` for the first time.
    pub fn enters(&mut self, at: StepAt, b: u32) -> BodyNo {
        // The run's own is the first.
        let body = BodyNo(u32::try_from(self.bodies.len() + 1).unwrap_or(u32::MAX));
        self.bodies.insert((at, b), body);
        body
    }
}

#[derive(Clone, Debug)]
pub enum Entry {
    Done(Value),
    Failed(Rc<Failure>),
    /// It called this run, whose end is what the step gives.
    Called(RunKey),
}

/// What a body waits for when no step of its own is left to do.
#[derive(Clone, Debug, Default)]
pub struct Held {
    pub on: Vec<RunKey>,
    /// Until when at most: a `timeout` around it.
    pub until: Option<i128>,
}

impl Held {
    pub fn join(&mut self, other: Held) {
        self.on.extend(other.on);
        self.until = [self.until, other.until].into_iter().flatten().min();
    }
}

/// A body in a run, in the order in which the run came to them: its own, a branch of a step, a task that it calls as a part
/// of itself. One that stands in another says so once, however deep they are ([`Journal::body`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct BodyNo(u32);

/// A step, by its number in the body it belongs to; or a state that the body reads, by its number among those.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct StepAt {
    pub body: BodyNo,
    pub n: u32,
}

/// A started run that failed its last try.
#[derive(Clone, Debug)]
pub struct Dead {
    pub run: RunKey,
    pub attempt: u32,
    pub error: Rc<Failure>,
    pub at: i128,
}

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
