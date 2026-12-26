//! What happens between commits: calls from outside every rule, what waits for their end, the clock, and what a test makes
//! go wrong. The states, and most of what changes them, are the program's own, in its module `kernel`; here is what no
//! function of it says: what is one commit, and what comes next.

use super::follows::Follows;
use super::program::Program;
use super::rng::{Rng, seed_for};
use super::time::Time;
use super::trace::Reply;
use super::{Int, R, Show, fail, overflow, settle, stop, undo};
use std::any::{Any, TypeId};
use std::cell::Cell;
use std::fmt::Debug;
use std::rc::Rc;

/// How many commits of one call may lose a race.
const CONFLICTS: u32 = 5;

/// What a program says of what waits and of what falls due.
pub trait Waits: Program {
    /// What may run: an item of the queue, or a run of a task.
    type Turn: Clone + Debug;
    /// A delivery of an event, or a call that a run left behind, with the commit it comes from.
    type Queued: Clone + Debug;
    /// What falls due: a timer, a deadline, the end of a sleep.
    type Falling: Clone + Debug;

    fn between(&mut self) -> &mut Between<Self>;
    fn counters(&self) -> Counters;
    /// A write like one of a rule: a step that is put back puts it back.
    fn set_counters(&mut self, counters: Counters);
    fn now(&self) -> Time;
    fn set_now(&mut self, now: Time);
    /// Sets the time: each timer is due next at its first time after it.
    fn set_time(&mut self, to: Time) -> R<()>;
    /// What may run now, in order.
    fn ready(&mut self) -> R<Vec<Self::Turn>>;
    /// Whose turn it is, by the whole name of the rule.
    fn who(&mut self, turn: Self::Turn) -> R<String>;
    /// How much is under way: deliveries that wait, and runs that have not ended.
    fn unfinished(&mut self) -> R<Int>;
    fn perform(&mut self, turn: Self::Turn) -> R<()>;
    /// Calls whom an item of the queue waits for.
    fn deliver(&mut self, queued: Self::Queued) -> R<()>;
    /// The lane of a delivery, by its commit and its listener. A call that a run left behind has none.
    fn lane(queued: &Self::Queued) -> Option<(Int, usize)>;
    /// What falls due, the first first.
    fn due(&mut self) -> R<Vec<(Time, Self::Falling)>>;
    fn falls(what: &Self::Falling) -> Falls;
    fn fall(&mut self, what: Self::Falling) -> R<()>;
    /// A call from outside of a rule, or the start of a task.
    fn begin(&mut self, event: Self::Event) -> R<()> {
        called(self, event).map(|_| ())
    }
    /// The call that a trace has: of the rule itself, where a task calls it for somebody through another.
    fn stands_for(event: Self::Event) -> Self::Event {
        event
    }
}

/// The numbers of the world that no rule of the program writes.
#[derive(Clone, Copy, Debug)]
pub struct Counters {
    pub commits: Int,
    pub starts: Int,
    pub ids: Int,
    pub seed: Int,
    pub words: Int,
}

/// One of the timers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timer {
    pub number: usize,
    /// The number of its rule.
    pub rule: usize,
    /// A call of the rule that changes nothing changes nothing at a later time either, in the same states.
    pub timeless: bool,
}

/// A kind of what falls due.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Falls {
    Timer(Timer),
    Deadline,
    Wake,
}

/// Which half of a call to the outside is lost.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Leg {
    Reply,
    Request,
}

impl Show for Leg {
    fn show(&self) -> String {
        if *self == Leg::Reply { "reply".into() } else { "request".into() }
    }
}

/// How many of the next calls each fault hits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Faults {
    pub conflicts: u32,
    pub requests: u32,
    pub replies: u32,
    pub twice: u32,
}

/// One thing that happened in a trace.
#[derive(Clone, Debug)]
pub struct Happened<P: Program> {
    pub event: P::Event,
    pub reply: Reply<P::Out>,
    pub at: Time,
    pub world: P::World,
}

/// How a call to the outside ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Replies,
    LosesReply,
    LosesRequest,
    Twice,
    Crashes,
}

/// Which calls to the outside go wrong, counted from the first one of a trace.
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    pub from: usize,
    /// And every one after it.
    pub on: bool,
    pub how: Answer,
}

/// What becomes of the calls to the outside in a trace.
#[derive(Clone, Debug)]
pub enum Outside {
    /// Now and then one is lost, or cut off by a crash.
    Drawn { crash: bool },
    /// It is written down. `made`: of each so far, whether it can be lost.
    Planned { plan: Plan, made: Vec<bool> },
}

/// What a trace adds to a run.
#[derive(Clone, Debug)]
pub struct Traced<P: Waits> {
    pub steps: Vec<Happened<P>>,
    /// The timers that fire, by the numbers of their rules.
    pub fires: &'static [usize],
    /// `None`: a call to the outside is answered as a test asked for.
    pub outside: Option<Outside>,
    /// Deliveries that may come once more.
    pub again: Vec<P::Queued>,
}

impl<P: Waits> Default for Traced<P> {
    fn default() -> Self {
        Traced { steps: Vec::new(), fires: &[], outside: None, again: Vec::new() }
    }
}

/// The run whose end a call of a test waits for, of whichever task.
#[derive(Clone, Debug)]
pub struct Awaited {
    task: TypeId,
    key: Rc<dyn Any>,
    /// The call began it: it is one attempt.
    pub is_direct: bool,
    /// How it ended, a `Reply`.
    pub end: Option<Rc<dyn Any>>,
}

impl Awaited {
    pub fn new<T: 'static, K: 'static>(key: K, is_direct: bool) -> Self {
        Awaited { task: TypeId::of::<T>(), key: Rc::new(key), is_direct, end: None }
    }

    /// Whether it is the run of the task `T` with this key.
    pub fn is<T: 'static, K: PartialEq + 'static>(&self, key: &K) -> bool {
        self.task == TypeId::of::<T>() && self.key.downcast_ref::<K>() == Some(key)
    }
}

/// What a run of a check knows beside its world.
#[derive(Clone, Debug)]
pub struct Between<P: Waits> {
    pub faults: Faults,
    /// Where an order is drawn from; without it nothing overtakes.
    pub order: Option<Rng>,
    pub traced: Option<Traced<P>>,
    pub awaited: Option<Awaited>,
    /// The seed of the checks: every run of one has its own from it.
    pub base: u64,
    /// A test set the seed that words are drawn from.
    pub seeded: bool,
    /// The world is the end of another test's, and so is its seed.
    pub goes_on: bool,
    /// It is no check but an app: chance is the system's.
    pub is_app: bool,
    /// What the pass over a run waits for from the outside.
    pub away: Away,
}

impl<P: Waits> Default for Between<P> {
    fn default() -> Self {
        Between {
            faults: Faults::default(),
            order: None,
            traced: None,
            awaited: None,
            base: 0,
            seeded: false,
            goes_on: false,
            is_app: false,
            away: Away::default(),
        }
    }
}

/// What a pass waits for so far.
#[derive(Clone, Debug, Default)]
pub struct Away {
    /// Calls to the outside, by their places among those that are out.
    pub calls: Vec<usize>,
    /// When the first `race` is over in which a branch waits.
    pub until: Option<Time>,
}

// ---- calls ----

/// A call from outside every rule: one commit, or nothing at all.
pub fn commit<P: Waits, T>(m: &mut P, call: impl Fn(&mut P) -> R<T>) -> R<T> {
    let mut lost = 0;
    while m.between().faults.conflicts > 0 {
        undo::undone(m, &call)?;
        m.between().faults.conflicts -= 1;
        lost += 1;
        if lost == CONFLICTS {
            return Err(fail("Contended", Vec::new()));
        }
    }
    let value = call(m)?;
    committed(m);
    Ok(value)
}

pub fn committed<P: Waits>(m: &mut P) {
    let mut counters = m.counters();
    counters.commits += 1;
    m.set_counters(counters);
}

/// A call by a test: a commit, and then everything that it causes.
pub fn call<P: Waits, T>(m: &mut P, call: impl Fn(&mut P) -> R<T>) -> R<T> {
    let reply = settle(commit(m, call))?;
    run_ready(m)?;
    Ok(reply?)
}

/// A call that is a step of a trace.
pub fn called<P: Waits>(m: &mut P, event: P::Event) -> R<Reply<P::Out>> {
    called_with(m, |_| Ok(event.clone()))
}

/// The same where defaults stand for some arguments: they are evaluated in the commit of the call.
pub fn called_with<P: Waits>(m: &mut P, event: impl Fn(&mut P) -> R<P::Event>) -> R<Reply<P::Out>> {
    let bound = Cell::new(None);
    let reply = settle(commit(m, |m| {
        let event = event(m)?;
        let out = m.call(&event);
        bound.set(Some(event));
        Ok(out??)
    }))?;
    if let Some(event) = bound.into_inner() {
        happened(m, event, reply.clone());
    }
    Ok(reply)
}

/// The step of a trace that something was.
pub fn happened<P: Waits>(m: &mut P, event: P::Event, reply: Reply<P::Out>) {
    let event = P::stands_for(event);
    let at = m.now();
    let world = m.between().traced.is_some().then(|| m.world().clone());
    if let (Some(traced), Some(world)) = (&mut m.between().traced, world) {
        traced.steps.push(Happened { event, reply, at, world });
    }
}

// ---- the queue ----

/// One of `n`: the first, unless an order is drawn.
pub fn pick<P: Waits>(m: &mut P, n: usize) -> usize {
    m.between().order.as_mut().map_or(0, |rng| one_of(rng, n))
}

/// One of `0..n`: nothing is drawn of one.
pub fn one_of(rng: &mut Rng, n: usize) -> usize {
    if n > 1 { rng.count(n as u64) } else { 0 }
}

/// Runs what waits, and what that causes, until nothing does.
pub fn run_ready<P: Waits>(m: &mut P) -> R<()> {
    run_after(m, &mut Follows::default())
}

/// The same, as more of what follows a call.
pub fn run_after<P: Waits>(m: &mut P, call: &mut Follows) -> R<()> {
    loop {
        let mut ready = m.ready()?;
        if ready.is_empty() {
            return Ok(());
        }
        let n = pick(m, ready.len());
        let turn = ready.swap_remove(n);
        if !call.turn()? {
            m.perform(turn)?;
            continue;
        }
        let (who, before) = (m.who(turn.clone())?, m.unfinished()?);
        m.perform(turn)?;
        if m.unfinished()? >= before {
            call.goes_on(who);
        }
    }
}

/// An item left the queue. In a trace a delivery may come once more, and the one of its lane before it no longer.
pub fn taken<P: Waits>(m: &mut P, queued: &P::Queued) {
    if let (Some(traced), Some(lane)) = (&mut m.between().traced, P::lane(queued)) {
        traced.again.retain(|q| P::lane(q) != Some(lane));
        traced.again.push(queued.clone());
    }
}

// ---- time ----

/// `clock.at(t)`: it is `t`, and nothing happened on the way.
pub fn at<P: Waits>(m: &mut P, t: Time) -> R<()> {
    if t.0 < 0 {
        return Err(stop("E-CLAIM", "a time before the world began"));
    }
    m.set_time(t)
}

/// How many things may fall due in one advance of a trace. A test has no such end: it says how far time goes.
const FALLEN: u32 = 100;

/// `clock.advance(d)`: everything that falls due until then happens at its time.
pub fn advance<P: Waits>(m: &mut P, d: Time) -> R<()> {
    if d.0 < 0 {
        return Err(stop("E-CLAIM", "time does not go back: `clock.advance` of less than nothing"));
    }
    let target = Time(m.now().0.checked_add(d.0).ok_or_else(overflow)?);
    let mut fell = 0;
    loop {
        let due = what_is_due(m)?;
        if due.first().is_none_or(|(at, _)| *at > target) {
            return m.set_time(target);
        }
        first_due(m, due)?;
        run_ready(m)?;
        fell += 1;
        if m.between().traced.is_some() && fell == FALLEN {
            return Ok(());
        }
    }
}

/// `tasks.drain()`: time passes until no run sleeps.
pub fn drain<P: Waits>(m: &mut P) -> R<()> {
    let mut call = Follows::default();
    run_after(m, &mut call)?;
    loop {
        let mut due = what_is_due(m)?;
        if !due.iter().any(|(_, what)| P::falls(what) == Falls::Wake) {
            let now = m.now();
            return m.set_time(now);
        }
        due.retain(|(_, what)| !matches!(P::falls(what), Falls::Timer(_)));
        call.turn()?;
        first_due(m, due)?;
        run_after(m, &mut call)?;
    }
}

/// What falls due and may: a trace has only some of the timers.
pub fn what_is_due<P: Waits>(m: &mut P) -> R<Vec<(Time, P::Falling)>> {
    let mut due = m.due()?;
    if let Some(traced) = &m.between().traced {
        due.retain(|(_, what)| !matches!(P::falls(what), Falls::Timer(t) if !traced.fires.contains(&t.rule)));
    }
    Ok(due)
}

/// Does the first thing that is due. Of several at one time a test does the first in the source: it has one story. A
/// trace has all of them.
pub fn first_due<P: Waits>(m: &mut P, mut due: Vec<(Time, P::Falling)>) -> R<()> {
    if due.is_empty() {
        return Ok(());
    }
    let n = if m.between().traced.is_some() { pick(m, tied(&due)) } else { 0 };
    comes_due(m, due.swap_remove(n))
}

/// How many of these, the first first, are due when the first is.
pub fn tied<T>(due: &[(Time, T)]) -> usize {
    due.iter().take_while(|(at, _)| Some(at) == due.first().map(|(first, _)| first)).count()
}

/// The n-th of them happens: what else is due waits, and so does what this one causes. False: it is not there.
pub fn falls_due<P: Waits>(m: &mut P, n: usize) -> R<bool> {
    let mut due = what_is_due(m)?;
    if n >= tied(&due) {
        return Ok(false);
    }
    comes_due(m, due.swap_remove(n)).map(|()| true)
}

/// The same, of several at one time the first in the source: nothing is drawn.
pub fn next_due<P: Waits>(m: &mut P) -> R<()> {
    let mut due = what_is_due(m)?;
    if due.is_empty() { Ok(()) } else { comes_due(m, due.swap_remove(0)) }
}

fn comes_due<P: Waits>(m: &mut P, (at, what): (Time, P::Falling)) -> R<()> {
    let now = m.now().max(at);
    m.set_now(now);
    m.fall(what)
}

/// The rule of a timer. It is no step of a trace when it changed nothing, refused nothing and made nothing run.
pub fn fire<P: Waits>(m: &mut P, event: impl Fn(&mut P) -> R<P::Event>) -> R<()> {
    let Some(steps) = m.between().traced.as_ref().map(|t| t.steps.len()) else {
        return called_with(m, event).map(drop);
    };
    let (world, ready) = (m.world().clone(), m.ready()?.len());
    let reply = called_with(m, event)?;
    if reply.is_ok()
        && world == *m.world()
        && ready == m.ready()?.len()
        && let Some(traced) = &mut m.between().traced
    {
        traced.steps.truncate(steps);
    }
    Ok(())
}

/// The rule of a deadline has moved its place.
pub fn passed<P: Waits>(m: &mut P, event: P::Event, reply: P::Out) {
    committed(m);
    happened(m, event, Ok(reply));
}

// ---- what only a test says ----

/// `store.conflict(n)`.
pub fn conflict<P: Waits>(m: &mut P, n: Int) -> R<()> {
    more(&mut m.between().faults.conflicts, n)
}

/// `net.duplicate(n)`.
pub fn duplicate<P: Waits>(m: &mut P, n: Int) -> R<()> {
    more(&mut m.between().faults.twice, n)
}

/// `net.drop(n, leg)`.
pub fn lose<P: Waits>(m: &mut P, n: Int, leg: Leg) -> R<()> {
    let faults = &mut m.between().faults;
    more(if leg == Leg::Reply { &mut faults.replies } else { &mut faults.requests }, n)
}

fn more(fault: &mut u32, n: Int) -> R<()> {
    let sum = u32::try_from(n).ok().and_then(|n| fault.checked_add(n));
    *fault = sum.ok_or_else(|| stop("E-CLAIM", "a count of faults is from 0 to 2^32 - 1"))?;
    Ok(())
}

/// `random.seed(n)`.
pub fn seed<P: Waits>(m: &mut P, n: Int) {
    let counters = m.counters();
    m.set_counters(Counters { words: n & Int::from(u64::MAX), ..counters });
    m.between().seeded = true;
}

// ---- runs ----

/// Gives the world of a run its seed, unless another handed its own on.
fn seed_world<P: Waits>(m: &mut P, seed: u64) {
    if m.between().goes_on {
        return;
    }
    let seed = Int::from(seed);
    let counters = m.counters();
    let words = if m.between().seeded { counters.words } else { seed };
    m.set_counters(Counters { seed, words, ..counters });
}

/// A trace begins, in a world of this seed. Of what was said where it starts the seed of chance goes on, and the faults
/// that nothing has come to yet: `@given(net.drop(1))` of a law spoils a call of its trace.
pub fn trace<P: Waits>(m: &mut P, seed: u64) {
    let Between { faults, base, seeded, .. } = *m.between();
    *m.between() = Between { faults, base, seeded, ..Between::default() };
    seed_world(m, seed);
}

/// What is drawn from here on begins at `seed`, and identities are counted from `ids`.
pub fn chance_from<P: Waits>(m: &mut P, seed: u64, ids: u64) {
    let counters = m.counters();
    m.set_counters(Counters { words: seed.into(), ids: ids.into(), ..counters });
}

/// A run of a test begins, whose name has its arguments: `shop.sells(3, _)`.
pub fn test<P: Waits>(m: &mut P, name: &str) {
    let seed = seed_for(m.between().base, &format!("{name}#world"), 0);
    seed_world(m, seed);
    let order = seed_for(m.between().base, &format!("{name}#order"), 0);
    m.between().order = Some(Rng::new(order));
}
