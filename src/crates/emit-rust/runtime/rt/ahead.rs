//! `eventually` and `within`: what a trace must still reach, and what comes after its last step.

use super::choice::Passes;
use super::law::open;
use super::time::Time;
use super::trace::{Moment, Tail, Trace};
use super::world::{Falls, Traced, next_due, what_is_due};
use super::{Int, R, stop};
use std::collections::BTreeSet;

/// How many things may fall due, and how much may run after each of them, before nobody looks any longer.
const WATCHED: u32 = 1000;
/// The same where the law says for how long it asks: that may be an hour of a timer that rings every second.
const WATCHED_FOR_A_TIME: u32 = 10_000;

/// The worlds after the last step, as they are seen.
struct Watch<P: Passes> {
    tail: Tail<P::World>,
    last: P::World,
    /// How many steps the trace has.
    steps: usize,
}

impl<P: Passes> Watch<P> {
    /// Takes what happened now, and says whether that changed something.
    fn has_changed(&mut self, m: &mut P) -> bool {
        let mut changed = false;
        for step in m.between().traced.iter_mut().flat_map(|t| std::mem::take(&mut t.steps)) {
            changed |= step.world != self.last;
            self.last.clone_from(&step.world);
            let index = self.steps + self.tail.worlds.len() + 1;
            self.tail.worlds.push(Moment::new(step.world, step.at.0, index));
        }
        changed
    }
}

/// What comes after the last of the `steps` steps of a trace of law number `l`: nobody calls any more, nothing goes wrong
/// and nothing is drawn; what waits runs, and what is due happens at its time.
pub fn look<P: Passes>(m: &mut P, l: usize, steps: usize) -> R<Tail<P::World>> {
    let passing = &P::passing()[l];
    m.between().traced = Some(Traced { fires: passing.fires, ..Traced::default() });
    // No question goes beyond that.
    let until: Option<Int> = passing.horizon.map(|d| m.now().0.saturating_add(d.0));
    let mut watch = Watch::<P> { tail: Tail::default(), last: m.world().clone(), steps };
    // The timers that rang since something changed, and changed nothing.
    let mut idle = BTreeSet::new();
    for _ in 0..until.map_or(WATCHED, |_| WATCHED_FOR_A_TIME) {
        for _ in 0..WATCHED {
            let Some(first) = m.ready()?.into_iter().next() else { break };
            m.perform(first)?;
        }
        if watch.has_changed(m) {
            idle.clear();
        }
        if !m.ready()?.is_empty() {
            break;
        }
        let due = what_is_due(m)?;
        let is_idle = |what| matches!(P::falls(what), Falls::Timer(t) if t.timeless && idle.contains(&t.number));
        let next = due.first().filter(|_| !due.iter().all(|(_, what)| is_idle(what)));
        let Some((at, what)) = next.map(|(at, what)| (at.0, P::falls(what))) else {
            watch.tail.rest = true;
            break;
        };
        watch.tail.end = at;
        if until.is_some_and(|until| at > until) {
            break;
        }
        next_due(m)?;
        let changed = watch.has_changed(m);
        match what {
            Falls::Timer(t) if !changed && m.ready()?.is_empty() => drop(idle.insert(t.number)),
            _ => idle.clear(),
        }
    }
    Ok(watch.tail)
}

/// `t.within(d, p)`, and `t.eventually(p)`: whether `holds` is true of a world from the one with the number `here` on, no
/// later than `within` after it. What the trace neither shows nor rules out is [`open`].
pub fn comes<E, O, W>(
    trace: &Trace<E, O, W>,
    here: usize,
    within: Option<Time>,
    mut holds: impl FnMut(&Moment<W>) -> R<bool>,
) -> R<bool> {
    let mut worlds = trace.states.iter().chain(&trace.tail.worlds).skip(here).peekable();
    let Some(from) = worlds.peek().map(|world| Moment::at(world)) else {
        return Err(stop("E-RUNTIME", "a step that the trace does not have"));
    };
    if within.is_some_and(|d| d.0 < 0) {
        return Err(stop("E-CLAIM", "`within` less than nothing"));
    }
    let until = within.map(|d| from.saturating_add(d.0));
    for world in worlds {
        if until.is_some_and(|until| Moment::at(world) > until) {
            return Ok(false);
        }
        if holds(world)? {
            return Ok(true);
        }
    }
    // All that happens before the end of the tail was seen, and at rest nothing happens any more.
    let is_over = trace.tail.rest || until.is_some_and(|until| until < trace.tail.end);
    if is_over { Ok(false) } else { Err(open()) }
}
