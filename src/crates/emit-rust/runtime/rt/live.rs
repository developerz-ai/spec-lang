//! The world of an app in which something waits. The time is the system's, chance too, and of what may run next the first
//! does.

use super::app::{Rule, State};
use super::chance::system_word;
use super::data::Data;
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
    let seed = Int::from(system_word()? & u64::from(u32::MAX));
    let counters = m.counters();
    m.set_counters(Counters { seed, ..counters });
    m.set_time(now)?;
    let world = m.world().clone();
    m.stand(world)
}

fn next<P: Between>(m: &mut P) -> R<Option<Time>> {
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
