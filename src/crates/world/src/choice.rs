//! What happens next: which of the things that could, and which of several that wait. The engine, the LIR evaluator and
//! every printed runtime draw it alike, so the same trace happens on all of them.

use crate::rng::Rng;

/// What could happen next in a trace.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct View {
    /// A rule may be called.
    pub calls: bool,
    /// How many things wait to run.
    pub ready: u32,
    /// Time passes.
    pub timed: bool,
    /// How many deliveries that were made may come once more.
    pub again: u32,
    /// The process may stop.
    pub crash: bool,
}

/// What happens next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A rule is called.
    Call,
    /// The n-th thing that waits runs.
    Ready(u32),
    /// Time passes.
    Advance,
    /// The n-th delivery that was made comes once more.
    Again(u32),
    /// The process stops.
    Crash,
}

/// One of what `view` allows, `None` when that is nothing: `below(sum of the weights)` among the kinds it allows, in the
/// order of [`Kind`], then [`one_of`] how many there are. Where only a call is possible nothing is drawn.
pub fn draw(rng: &mut Rng, view: &View) -> Option<Kind> {
    let kinds = [
        (4, u32::from(view.calls), Kind::Call),
        (4, view.ready, Kind::Ready(0)),
        (2, u32::from(view.timed), Kind::Advance),
        (1, view.again, Kind::Again(0)),
        (1, u32::from(view.crash), Kind::Crash),
    ];
    let possible = || kinds.iter().filter(|(_, n, _)| *n > 0);
    if possible().count() == usize::from(view.calls) {
        return view.calls.then_some(Kind::Call);
    }
    let mut at = rng.below(possible().map(|(weight, _, _)| weight).sum());
    for (weight, n, kind) in possible() {
        if at < *weight {
            return Some(match kind {
                Kind::Ready(_) => Kind::Ready(one_of(rng, *n)),
                Kind::Again(_) => Kind::Again(one_of(rng, *n)),
                alone => *alone,
            });
        }
        at -= weight;
    }
    None
}

/// A trace that has so many steps gets no further choice. One choice is few of them, but for time that passes: that sets
/// off a hundred things at most, each with all that follows it.
///
/// The longest trace of `src/corpus/laws-of-a-hundred-beats` has 1,996, four under it: whoever adds some beats there gets a
/// digest from traces that end here.
pub const LONG: usize = 2_000;

/// A length of time near one that the program names, in nanoseconds: one of them, one more, one less, or any up to twice
/// the longest.
pub fn length(rng: &mut Rng, named: &[i128]) -> i128 {
    let how = rng.below(4);
    if how == 3 {
        return rng.between(0, named.iter().max().copied().unwrap_or(0).saturating_mul(2));
    }
    let near = rng.pick(named).copied().unwrap_or(0);
    near.saturating_add([0, 1, -1][how as usize]).max(0)
}

/// How many things of a type a close trace is about at most.
pub fn few(rng: &mut Rng) -> usize {
    1 + one_of(rng, 3) as usize
}

/// How far time goes in a close trace that stands `by` before the next moment, in nanoseconds: just before it, just after
/// it, or to it, which is `None`.
pub fn near(rng: &mut Rng, by: i128) -> Option<i128> {
    match rng.below(4) {
        0 => None,
        1 => Some(by.saturating_sub(1).max(1)),
        _ => Some(by.saturating_add(1)),
    }
}

/// One of `0..n`: `below(n)`, and nothing is drawn of one.
pub fn one_of(rng: &mut Rng, n: u32) -> u32 {
    if n > 1 { u32::try_from(rng.below(u64::from(n))).unwrap_or(0) } else { 0 }
}

/// Which of several things that wait comes first, each time a run has to know.
#[derive(Clone, Debug, Default)]
pub enum Picks {
    /// The first: nothing overtakes.
    #[default]
    First,
    Drawn(Rng),
}

impl Picks {
    pub fn pick(&mut self, n: u32) -> u32 {
        match self {
            Picks::First => 0,
            Picks::Drawn(rng) => one_of(rng, n),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_only_has_calls_draws_nothing() {
        let (mut rng, untouched) = (Rng::new(7), Rng::new(7).next_u64());
        assert_eq!(draw(&mut rng, &View { calls: true, ..View::default() }), Some(Kind::Call));
        assert_eq!(draw(&mut rng, &View::default()), None);
        assert_eq!(Picks::Drawn(rng.clone()).pick(1), 0);
        assert_eq!(rng.next_u64(), untouched);
    }

    /// Every kind that is allowed comes, every number of it, and no other.
    #[test]
    fn whatever_is_possible_happens() {
        let mut rng = Rng::new(1);
        let mut seen = |view: View| {
            let mut kinds: Vec<Kind> = (0..500).filter_map(|_| draw(&mut rng, &view)).collect();
            kinds.sort_by_key(|k| format!("{k:?}"));
            kinds.dedup();
            kinds
        };
        let all = [Kind::Again(0), Kind::Call, Kind::Ready(0), Kind::Ready(1), Kind::Ready(2)];
        assert_eq!(seen(View { calls: true, ready: 3, again: 1, ..View::default() }), all);
        assert_eq!(seen(View { again: 2, ..View::default() }), [Kind::Again(0), Kind::Again(1)]);
        assert_eq!(seen(View { timed: true, crash: true, ..View::default() }), [Kind::Advance, Kind::Crash]);
        let mut picks = Picks::Drawn(Rng::new(1));
        let picked: std::collections::BTreeSet<u32> = (0..100).map(|_| picks.pick(3)).collect();
        assert_eq!(picked.len(), 3);
    }
}
