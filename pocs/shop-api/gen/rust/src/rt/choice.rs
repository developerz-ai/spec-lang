//! What happens in a trace of a program in which something waits: from its start, one choice after another, each drawn as
//! the engine draws it, and then done.

use super::close::Close;
use super::draw::{Seen, sights};
use super::law::{Executed, Next, callable, random_event};
use super::rng::Rng;
use super::runner::Note;
use super::time::Time;
use super::world::{Happened, Outside, Traced, Waits, advance, falls_due, happened, one_of, pick, tied, what_is_due};
use super::{Int, R};

/// How much of what waits runs after each call that leads to a start.
const SETTLED: u32 = 100;

/// What a trace of a law has beside calls.
#[derive(Debug)]
pub struct Passing {
    /// Time passes.
    pub timed: bool,
    /// But only while nothing waits: the law says by when something comes.
    pub prompt: bool,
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
    /// The lengths of time that were seen.
    fn times(_seen: &Seen<Self::Typed>) -> &[Int] {
        &[]
    }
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
pub fn next<P: Passes>(
    m: &mut P,
    rng: &mut Rng,
    l: usize,
    close: Option<&mut Close<P>>,
    run: &mut Executed<P>,
) -> Result<bool, Note> {
    let Some(next) = chosen(m, rng, l, close)? else { return Ok(false) };
    happens(m, rng, &next, run)?;
    Ok(true)
}

/// What happens next, in a `close` trace or in any other; `None` when nothing can.
pub fn chosen<P: Passes>(
    m: &mut P,
    rng: &mut Rng,
    l: usize,
    close: Option<&mut Close<P>>,
) -> Result<Option<Next<P::Event>>, Note> {
    let note = |h| Note::of(&h);
    let (law, passing) = (&P::laws()[l], &P::passing()[l]);
    let rules = Close::rules(close.as_deref(), law);
    let ready = m.ready().map_err(note)?.len();
    let again = m.between().traced.as_ref().map_or(0, |t| t.again.len());
    let kinds = [
        (4, !callable(m, &rules).is_empty(), Kind::Call),
        (4, ready > 0, Kind::Ready),
        (2, passing.timed && !(passing.prompt && ready > 0), Kind::Advance),
        (1, again > 0, Kind::Again),
        (1, passing.crash, Kind::Crash),
    ];
    Ok(match kind(rng, kinds) {
        None => None,
        Some(Kind::Call) => random_event(m, rng, &law.mentions, &rules, close)?.map(Next::Call),
        Some(Kind::Ready) => Some(Next::Ready(one_of(rng, ready))),
        Some(Kind::Again) => Some(Next::Again(one_of(rng, again))),
        Some(Kind::Crash) => Some(Next::Crash),
        Some(Kind::Advance) => {
            let falls = what_is_due(m).map_err(note)?;
            let due = (falls.first().map(|(at, _)| at.0.max(m.clock())), tied(&falls));
            let near = if close.is_some() && rng.chance(3, 4) { moment(m, rng, due) } else { None };
            // Until something is due, which happens alone so that a call may come before the next, or for any length.
            let is_next = near.is_none() && due.1 > 0 && rng.below(2) == 0;
            let any = |rng: &mut Rng| Next::Advance(length(rng, P::lengths()).0);
            near.or_else(|| Some(if is_next { Next::Due(one_of(rng, due.1)) } else { any(rng) }))
        }
    })
}

/// Time goes to the next moment, just before it or just after it: one at which something is `due`, and so many things, or
/// one that the world keeps, or a length of the program after it. `None` where none is to come.
fn moment<P: Passes>(m: &P, rng: &mut Rng, (due, n): (Option<Int>, usize)) -> Option<Next<P::Event>> {
    let now = m.clock();
    let seen = sights::<P>(|seen| P::see_world(m.world(), seen));
    let kept = seen.first().map_or(&[][..], P::times);
    let edges = kept.iter().flat_map(|t| P::lengths().iter().map(|d| t.saturating_add(d.0)));
    let edge = edges.filter(|t| *t > now).min();
    let at = if due.is_some() && edge.is_some() && rng.chance(1, 2) { due } else { edge.or(due) }?;
    Some(match rng.below(4) {
        0 if due == Some(at) => Next::Due(one_of(rng, n)),
        0 => Next::Advance(at - now),
        1 => Next::Advance((at - now - 1).max(1)),
        _ => Next::Advance((at - now).saturating_add(1)),
    })
}

/// Does it, with the trace's own stream for every order that is drawn on the way, and the steps that it is. False: it is
/// not possible here.
pub fn happens<P: Passes>(
    m: &mut P,
    rng: &mut Rng,
    next: &Next<P::Event>,
    run: &mut Executed<P>,
) -> Result<bool, Note> {
    let done = drawing(m, rng, |m| does(m, next));
    taken(m, run);
    done.map_err(|h| Note::of(&h))
}

fn does<P: Passes>(m: &mut P, next: &Next<P::Event>) -> R<bool> {
    match next {
        Next::Call(event) => return Ok(m.drawn(event.clone(), P::begin)?.is_some()),
        Next::Ready(n) => match m.ready()?.into_iter().nth(*n) {
            Some(turn) => m.perform(turn)?,
            None => return Ok(false),
        },
        Next::Again(n) => {
            let again = m.between().traced.as_mut().map(|t| &mut t.again).filter(|again| *n < again.len());
            let Some(item) = again.map(|again| again.remove(*n)) else { return Ok(false) };
            m.deliver(item)?;
        }
        Next::Due(n) => return falls_due(m, *n),
        Next::Advance(by) => advance(m, Time(*by))?,
        // What had stopped half way is no more than its journal.
        Next::Crash => P::crash().into_iter().for_each(|(event, unit)| happened(m, event, Ok(unit))),
    }
    Ok(true)
}

/// The steps that happened since somebody last took them.
pub(super) fn taken<P: Passes>(m: &mut P, run: &mut Executed<P>) {
    let steps = m.between().traced.as_mut().map(|t| std::mem::take(&mut t.steps));
    for Happened { event, reply, at, world } in steps.into_iter().flatten() {
        run.push(event, reply, at.0, world);
    }
}
