//! The world of an app in which something waits. The time is the system's, chance too, and of what may run next the first
//! does.

use super::app::{Param, Rule, State};
use super::chance::system_word;
use super::data::{Data, Ty};
use super::program::Program;
use super::time::Time;
use super::world::{Counters, Waits as Between, commit, first_due, what_is_due};
use super::{Int, R};

/// What of an app waits, and what its store keeps of that.
#[derive(Debug)]
pub struct Waits<P: Program> {
    /// Without it the program only keeps replies.
    pub live: Option<Live<P>>,
    /// Something can fall due.
    pub falls: bool,
    pub tasks: &'static [Task],
    /// The states of the module `kernel`, each by its name.
    pub states: &'static [State],
    /// Those states as data; and the machine with them from data, `None` when the data is not of their types.
    pub kernel_data: fn(&P) -> Data,
    pub data_kernel: fn(&mut P, &Data) -> Option<()>,
    pub kept: &'static [Kept<P>],
    /// What its tasks ask of the outside. With any, `calls` has those that are out, and `key` says that of a run.
    pub asks: &'static [Ask],
    pub calls: Option<Outside<P>>,
}

/// Which call to the outside it is: the same whenever this step of this run is asked again.
#[derive(Clone, Debug)]
pub struct Key {
    /// The task, the run's own key and the step: `parcels.bring/7/1.0.2`.
    pub run: String,
    /// The number of the store, drawn when it began: two stores may have a run of the same key.
    pub store: Int,
}

/// An operation that a library makes: `make` is given the name, the key and the arguments, and gives the answer, or nothing
/// where the call was lost. It may take its time, and is asked on a thread of its own.
#[derive(Debug)]
pub struct Ask {
    /// `http.call`.
    pub name: &'static str,
    pub params: &'static [Param],
    pub result: &'static Ty,
    pub make: fn(&str, &Key, Vec<Data>) -> Came,
}

#[derive(Debug)]
pub struct Outside<P> {
    pub calls: fn(&P) -> &Calls,
    pub calls_mut: fn(&mut P) -> &mut Calls,
    pub key: fn(&mut P, Run) -> R<Option<String>>,
    /// The number that was drawn when the world began.
    pub store: fn(&P) -> Int,
    /// A reply has come for the run: it sleeps no more.
    pub rouse: fn(&mut P, Run) -> R<()>,
}

/// A task: a run finishes on the body it began with.
#[derive(Debug)]
pub struct Task {
    pub qualified: &'static str,
    /// The hash of what a pass over a run evaluates by itself.
    pub body: &'static str,
    /// The state that has its runs.
    pub runs: &'static str,
}

/// A list that a handler keeps, taken out of it: `sent` of `out`.
#[derive(Debug)]
pub struct Kept<P> {
    pub library: &'static str,
    pub handler: &'static str,
    pub name: &'static str,
    pub take: fn(&mut P) -> Data,
}

/// What one step was: something that was ready, or something that fell due.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Did {
    Ran,
    Fell,
}

/// Calls a rule with its arguments, none for a default.
type Call<P> = fn(&mut P, &Rule<P>, &[Option<&Data>]) -> R<Data>;

/// What moves a world on, for whoever knows no more of the program than that it is one.
#[derive(Debug)]
pub struct Live<P> {
    /// A machine is an app's, whose chance is the system's.
    pub open: fn(&mut P),
    /// The world begins: whatever is in it is where it is since then, and no timer was due before.
    pub start: fn(&mut P, Time) -> R<()>,
    pub now: fn(&P) -> Time,
    /// It is so late now: nothing is due before.
    pub reach: fn(&mut P, Time) -> R<()>,
    /// When the next thing falls due.
    pub next: fn(&mut P) -> R<Option<Time>>,
    /// Whether `advance` would do something.
    pub is_busy: fn(&mut P, Time) -> R<bool>,
    /// Does the first thing that is ready, else the first that is due then or before.
    pub advance: fn(&mut P, Time) -> R<Option<Did>>,
    /// A call of a rule by the app's user: one commit.
    pub call: Call<P>,
}

impl<P: Between> Live<P> {
    pub const fn of() -> Self {
        Live { open, start, now: P::now, reach: P::set_time, next, is_busy, advance, call }
    }
}

fn open<P: Between>(m: &mut P) {
    m.between().is_app = true;
}

fn start<P: Between>(m: &mut P, now: Time) -> R<()> {
    // As many bits as a number of any JSON has.
    let seed = Int::from(system_word()? >> 11);
    let counters = m.counters();
    m.set_counters(Counters { seed, ..counters });
    m.set_time(now)?;
    let world = m.world().clone();
    m.stand(world)
}

pub(super) fn next<P: Between>(m: &mut P) -> R<Option<Time>> {
    Ok(what_is_due(m)?.first().map(|(at, _)| *at))
}

fn is_busy<P: Between>(m: &mut P, until: Time) -> R<bool> {
    Ok(!m.ready()?.is_empty() || next(m)?.is_some_and(|at| at <= until))
}

fn advance<P: Between>(m: &mut P, until: Time) -> R<Option<Did>> {
    let ready = m.ready()?;
    if let Some(turn) = ready.into_iter().next() {
        m.perform(turn)?;
        return Ok(Some(Did::Ran));
    }
    let due = what_is_due(m)?;
    if due.first().is_none_or(|(at, _)| *at > until) {
        return Ok(None);
    }
    first_due(m, due)?;
    Ok(Some(Did::Fell))
}

fn call<P: Between>(m: &mut P, rule: &Rule<P>, args: &[Option<&Data>]) -> R<Data> {
    commit(m, |m| (rule.call)(m, args))
}

// ---- calls to the outside ----

/// A run, by its task's place in `Waits::tasks` and its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Run {
    pub task: usize,
    pub number: Int,
}

/// A call that is out, or that nobody makes yet.
#[derive(Clone, Debug, PartialEq)]
pub struct Outgoing {
    pub run: Run,
    pub step: Vec<Int>,
    /// Its operation, by the place in `Waits::asks`.
    pub ask: usize,
    pub args: Vec<Data>,
    /// The number of the process that makes it.
    pub by: Option<Int>,
    /// The reply, until the run has taken it.
    pub came: Option<Came>,
}

/// What came back: the value, or nothing where the call was lost.
pub type Came = Option<Data>;

/// The calls of a world.
#[derive(Clone, Debug, Default)]
pub struct Calls {
    /// In the order in which the runs came to them.
    pub out: Vec<Outgoing>,
    /// The run whose pass it is.
    pub run: Option<Run>,
    /// How many calls there were when the pass began.
    pub old: usize,
}

impl Calls {
    /// Whether a pass over the run would come to nothing new: calls of it are out, and none has a reply.
    pub fn holds(&self, run: Run) -> bool {
        let mut own = self.out.iter().filter(|c| c.run == run).peekable();
        own.peek().is_some() && own.all(|c| c.came.is_none())
    }
}
