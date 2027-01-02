//! How much time a run saw pass: no age that a law or a rule asks about in it can be longer.

use crate::trace::TraceRun;
use spec_lang_engine::{Value, World};

/// From the oldest moment that the first world of `run` keeps, or from its start, to where the clock stood in the end, in
/// nanoseconds. A state may hold a moment as long ago as can be written.
pub(crate) fn lasted(run: &TraceRun) -> i128 {
    let Some(start) = run.worlds.first() else { return 0 };
    let ahead = run.tail.worlds.last().map_or(0, |last| last.world.now - start.now);
    run.after.passed().max(ahead).saturating_add(start.now.saturating_sub(oldest(start)))
}

/// Only a world that somebody led to has a past. One that is drawn may hold any moment, which says nothing of how old
/// anything grows: whether something in it was old enough only the comparisons know.
fn oldest(w: &World) -> i128 {
    let mut first = w.now;
    if first > 0 {
        w.states.iter().for_each(|v| earliest(v, &mut first));
        first = w.flight.entered.values().fold(first, |first, at| first.min(*at));
    }
    first
}

/// The least time in `v`, where it is before `first`. A length of time in a state counts as a moment: which of the two it
/// is no type says.
fn earliest(v: &Value, first: &mut i128) {
    let mut each = |xs: &mut dyn Iterator<Item = &Value>| xs.for_each(|x| earliest(x, first));
    match v {
        Value::Time(t) => *first = (*first).min(*t),
        Value::List(xs) | Value::Array(xs) => each(&mut xs.iter()),
        Value::Set(xs) => each(&mut xs.iter()),
        Value::Map(m) => each(&mut m.iter().flat_map(|(k, x)| [k, x])),
        Value::Tuple(xs) | Value::Record(_, xs) | Value::Variant(_, _, xs) => each(&mut xs.iter()),
        Value::Group(xs) => each(&mut xs.iter().map(|(_, x)| x)),
        _ => {}
    }
}
