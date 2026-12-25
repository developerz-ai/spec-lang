//! The calls to the outside that the runs of an app wait for. In an app such a step ends the pass where it stands: the call
//! goes out when the turn has been written, and the pass after its reply takes that for what the step gave. In a check the
//! step is made on the spot, as any other.

use super::data::{AsData, Data};
use super::live::{Calls, Did, Live, Outgoing, Outside, Run, next};
use super::task::{ASKED, AWAY, Kept, Tasks, end_pass, here, journalled, may_step, next_step, step};
use super::time::Time;
use super::world::{Away, first_due, what_is_due};
use super::{Failure, R, stop};

/// A program whose tasks ask somebody outside.
pub trait Asks: Tasks {
    fn calls(&self) -> &Calls;
    fn calls_mut(&mut self) -> &mut Calls;
    /// Of a turn that goes on with a run: which.
    fn run_of(turn: &Self::Turn) -> Option<Run>;
    /// The key of a run that lives, as `tasks.dead` has it.
    fn key(&mut self, run: Run) -> R<Option<String>>;
    /// The run sleeps until then, or no more.
    fn sleep(&mut self, run: Run, until: Option<Time>) -> R<()>;
}

/// A pass over a run, or any other turn; and whether the run waits for the outside after it.
pub fn perform<P: Asks>(m: &mut P, turn: P::Turn) -> R<()> {
    let run = P::run_of(&turn);
    let calls = m.calls_mut();
    (calls.run, calls.old) = (run, calls.out.len());
    m.between().away = Away::default();
    m.perform(turn)?;
    let Away { calls, until } = std::mem::take(&mut m.between().away);
    forget(m.calls_mut(), &calls);
    match run {
        Some(run) if until.is_some() && m.calls().holds(run) => m.sleep(run, until),
        _ => Ok(()),
    }
}

/// Takes the calls out that the run of the pass waits for no more.
fn forget(calls: &mut Calls, awaited: &[usize]) {
    let Some(run) = calls.run.take() else { return };
    let mut at = 0..;
    calls.out.retain(|c| at.next().is_some_and(|at| c.run != run || awaited.contains(&at)));
}

/// A step that asks the outside. `make` is how a check makes it.
pub fn ask<P: Asks, T: Clone + AsData>(
    m: &mut P,
    site: u32,
    (ask, fails): (usize, Option<&'static str>),
    args: Vec<Data>,
    make: impl FnOnce(&mut P) -> R<T>,
) -> R<T>
where
    P::Entry: Kept<T>,
{
    if !m.between().is_app {
        return step(m, site, make);
    }
    let number = next_step(m)?;
    journalled(m, number, site, |m| {
        let step = here(m)?.place(&[number]);
        let calls = m.calls_mut();
        let Some(run) = calls.run else { return Err(stop("E-RUNTIME", "a call to the outside by no run")) };
        if let Some(at) = calls.out.iter().position(|c| c.run == run && c.step == step) {
            let Some(came) = calls.out[at].came.take() else {
                let how = if at < calls.old { AWAY } else { ASKED };
                m.between().away.calls.push(at);
                return Err(end_pass(how));
            };
            let reply = match came {
                Some(value) => T::from_data(&value).map(Ok),
                None => fails.map(|name| Err(Failure::new(name, Vec::new()))),
            };
            return reply.ok_or_else(|| stop("E-CLAIM", "the outside gave no value of the type"));
        }
        may_step(m)?;
        let calls = m.calls_mut();
        let at = calls.out.len();
        calls.out.push(Outgoing { run, step, ask, args, by: None, came: None });
        m.between().away.calls.push(at);
        Err(end_pass(ASKED))
    })
}

impl<P: Asks> Outside<P> {
    pub const fn of() -> Self {
        Outside {
            calls: P::calls,
            calls_mut: P::calls_mut,
            key: P::key,
            store: |m| m.counters().seed,
            rouse: |m, run| m.sleep(run, None),
        }
    }
}

impl<P: Asks> Live<P> {
    /// The same for a program whose tasks ask the outside: a run that waits for a reply is not ready.
    pub const fn asking() -> Self {
        Live { is_busy, advance, ..Self::of() }
    }
}

fn ready<P: Asks>(m: &mut P) -> R<Vec<P::Turn>> {
    let mut ready = m.ready()?;
    ready.retain(|turn| !P::run_of(turn).is_some_and(|run| m.calls().holds(run)));
    Ok(ready)
}

fn is_busy<P: Asks>(m: &mut P, until: Time) -> R<bool> {
    Ok(!ready(m)?.is_empty() || next(m)?.is_some_and(|at| at <= until))
}

fn advance<P: Asks>(m: &mut P, until: Time) -> R<Option<Did>> {
    if let Some(turn) = ready(m)?.into_iter().next() {
        perform(m, turn)?;
        return Ok(Some(Did::Ran));
    }
    let due = what_is_due(m)?;
    if due.first().is_none_or(|(at, _)| *at > until) {
        return Ok(None);
    }
    let runs = |m: &mut P| -> R<Vec<_>> { Ok(m.ready()?.iter().filter_map(P::run_of).collect()) };
    let before = runs(m)?;
    first_due(m, due)?;
    // The time of a `race` is over: its run is looked at, though its calls are still out.
    let ready = m.ready()?;
    let is_woken = |run| !before.contains(&run) && m.calls().holds(run);
    let woken = ready.into_iter().find(|turn| P::run_of(turn).is_some_and(is_woken));
    woken.map_or(Ok(()), |turn| perform(m, turn))?;
    Ok(Some(Did::Fell))
}
