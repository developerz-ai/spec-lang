//! What happens in a trace of a program in which something waits: from its start, one choice after another, each drawn as
//! the engine draws it.

use super::law::{Executed, callable, random_event};
use super::rng::Rng;
use super::runner::Note;
use super::time::Time;
use super::world::{Happened, Outside, Traced, Waits, advance, first_due, happened, pick, what_is_due};
use super::{Int, R};

/// How much of what waits runs after each call that leads to a start.
const SETTLED: u32 = 100;

/// What a trace of a law has beside calls.
#[derive(Debug)]
pub struct Passing {
    /// Time passes.
    pub timed: bool,
    /// The process may stop.
    pub crash: bool,
    /// The timers that fire, by the numbers of their rules.
    pub fires: &'static [usize],
    /// The rules that a step can be of, by their numbers.
    pub caused: &'static [usize],
    /// The rules that it calls and that lead to a call to the outside, by their numbers.
    pub calls_out: &'static [usize],
    /// The longest time that it asks about after a step; `None` where it asks for more than one can say.
    pub horizon: Option<Time>,
}

/// A program whose traces have more in them than calls.
pub trait Passes: Waits {
    /// For each law, by its number.
    fn passing() -> &'static [Passing];
    /// Every length of time that the program names, ascending.
    fn lengths() -> &'static [Time];
    /// Whatever is still under way is gone.
    fn forget(&mut self) -> R<()>;
    /// The call that a crash is.
    fn crash() -> Option<(Self::Event, Self::Out)>;
    /// The tasks, by the numbers of their rules.
    fn tasks() -> &'static [usize] {
        &[]
    }
    /// The tasks that have a run under way, each by the number of its rule and its name.
    fn under_way(&self) -> Vec<(usize, &'static str)> {
        Vec::new()
    }
}

/// A kind of what comes next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// A rule is called.
    Call,
    /// One thing that waits runs.
    Ready,
    /// Time passes.
    Advance,
    /// A delivery comes once more.
    Again,
    /// The process stops.
    Crash,
}

/// One of the kinds of which there is something, by weight; `None` when there is nothing. Where only a call is possible
/// nothing is drawn.
fn kind(rng: &mut Rng, kinds: [(u64, bool, Kind); 5]) -> Option<Kind> {
    let possible: Vec<(u64, Kind)> = kinds.into_iter().filter(|(_, is, _)| *is).map(|(w, _, kind)| (w, kind)).collect();
    if let [] | [(_, Kind::Call)] = possible[..] {
        return possible.first().map(|(_, kind)| *kind);
    }
    let mut at = rng.below(possible.iter().map(|(weight, _)| weight).sum());
    for (weight, kind) in possible {
        if at < weight {
            return Some(kind);
        }
        at -= weight;
    }
    None
}

/// A length of time near one that the program names, or any up to twice the longest.
fn length(rng: &mut Rng, named: &[Time]) -> Time {
    let how = rng.below(4);
    if how == 3 {
        return Time(rng.between(0, named.last().map_or(0, |t| t.0.saturating_mul(2))).max(1));
    }
    let near = rng.pick(named).map_or(0, |t| t.0);
    let by: Int = [0, 1, -1][usize::try_from(how).unwrap_or(0)];
    Time(near.saturating_add(by).max(1))
}

/// Runs `f` with the trace's own stream for every order that it draws.
pub(super) fn drawing<P: Waits, T>(m: &mut P, rng: &mut Rng, f: impl FnOnce(&mut P) -> R<T>) -> R<T> {
    m.between().order = Some(rng.clone());
    let given = f(m);
    if let Some(after) = m.between().order.take() {
        *rng = after;
    }
    given
}

/// One of the calls that lead to the start of a trace, and some of what it causes.
pub fn lead<P: Passes>(m: &mut P, rng: &mut Rng, event: P::Event) -> R<()> {
    m.between().traced.get_or_insert_default();
    drawing(m, rng, |m| {
        m.drawn(event, P::begin)?;
        for _ in 0..SETTLED {
            let mut ready = m.ready()?;
            if ready.is_empty() {
                break;
            }
            let n = pick(m, ready.len());
            m.perform(ready.swap_remove(n))?;
        }
        Ok(())
    })
}

/// A task that has a run under way, of which no trace of law number `l` has a step.
pub fn stray<P: Passes>(m: &P, l: usize) -> Option<&'static str> {
    let caused = P::passing()[l].caused;
    m.under_way().into_iter().find(|(task, _)| !caused.contains(task)).map(|(_, name)| name)
}

/// The trace of law number `l` starts here. What is under way in the world of its `@given` goes on in it.
pub fn start<P: Passes>(m: &mut P, l: usize) -> R<()> {
    if P::laws()[l].given.is_empty() {
        m.forget()?;
    }
    let passing = &P::passing()[l];
    let outside = Some(Outside::Drawn { crash: passing.crash });
    m.between().traced = Some(Traced { fires: passing.fires, outside, ..Traced::default() });
    Ok(())
}

/// One choice, and the steps that it was. False when nothing can happen.
pub fn next<P: Passes>(m: &mut P, rng: &mut Rng, l: usize, run: &mut Executed<P>) -> Result<bool, Note> {
    let chosen = choose(m, rng, l);
    taken(m, run);
    chosen
}

/// A call from outside, and the step that it is.
pub fn step<P: Passes>(m: &mut P, event: P::Event, run: &mut Executed<P>) -> Result<(), Note> {
    let done = m.drawn(event, P::begin).map_err(|h| Note::of(&h));
    taken(m, run);
    done.map(|_| ())
}

/// The steps that happened since somebody last took them.
pub(super) fn taken<P: Passes>(m: &mut P, run: &mut Executed<P>) {
    let steps = m.between().traced.as_mut().map(|t| std::mem::take(&mut t.steps));
    for Happened { event, reply, at, world } in steps.into_iter().flatten() {
        run.push(event, reply, at.0, world);
    }
}

fn choose<P: Passes>(m: &mut P, rng: &mut Rng, l: usize) -> Result<bool, Note> {
    let note = |h| Note::of(&h);
    let (law, passing) = (&P::laws()[l], &P::passing()[l]);
    let mut ready = m.ready().map_err(note)?;
    let again = m.between().traced.as_ref().map_or(0, |t| t.again.len());
    let kinds = [
        (4, !callable(m, law.traced).is_empty(), Kind::Call),
        (4, !ready.is_empty(), Kind::Ready),
        (2, passing.timed, Kind::Advance),
        (1, again > 0, Kind::Again),
        (1, passing.crash, Kind::Crash),
    ];
    let Some(kind) = kind(rng, kinds) else { return Ok(false) };
    if kind == Kind::Call {
        let Some(event) = random_event(m, rng, &law.mentions, law.traced)? else { return Ok(false) };
        drawing(m, rng, |m| m.drawn(event, P::begin)).map_err(note)?;
        return Ok(true);
    }
    // Nothing settles after the one thing that is due, so a call can come between two that were due together.
    let one = kind == Kind::Advance && !what_is_due(m).map_err(note)?.is_empty() && rng.below(2) == 0;
    let by = (kind == Kind::Advance && !one).then(|| length(rng, P::lengths()));
    let happens = |m: &mut P| match kind {
        Kind::Call => Ok(()),
        Kind::Ready => {
            let n = pick(m, ready.len());
            m.perform(ready.swap_remove(n))
        }
        Kind::Advance => match by {
            Some(by) => advance(m, by),
            None => what_is_due(m).and_then(|due| first_due(m, due)),
        },
        Kind::Again => {
            let n = pick(m, again);
            let item = m.between().traced.as_mut().map(|t| t.again.remove(n));
            item.map_or(Ok(()), |item| m.deliver(item))
        }
        Kind::Crash => {
            // What had stopped half way is no more than its journal.
            P::crash().into_iter().for_each(|(event, unit)| happened(m, event, Ok(unit)));
            Ok(())
        }
    };
    drawing(m, rng, happens).map_err(note)?;
    Ok(true)
}
