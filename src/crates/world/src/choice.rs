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
    /// How many deliveries that were made may come once more.
    pub again: u32,
}

/// What happens next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A rule is called.
    Call,
    /// The n-th thing that waits runs.
    Ready(u32),
    /// The n-th delivery that was made comes once more.
    Again(u32),
}

/// One of what `view` allows, `None` when that is nothing: `below(sum of the weights)` among the kinds it allows, in the
/// order of [`Kind`], then [`one_of`] how many there are. Where only a call is possible nothing is drawn.
pub fn draw(rng: &mut Rng, view: &View) -> Option<Kind> {
    let weights = [(4, u32::from(view.calls)), (4, view.ready), (1, view.again)];
    let [call, ready, again] = weights.map(|(weight, n)| if n > 0 { weight } else { 0 });
    if ready + again == 0 {
        return view.calls.then_some(Kind::Call);
    }
    let at = rng.below(call + ready + again);
    Some(if at < call {
        Kind::Call
    } else if at < call + ready {
        Kind::Ready(one_of(rng, view.ready))
    } else {
        Kind::Again(one_of(rng, view.again))
    })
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
        assert_eq!(seen(View { calls: true, ready: 3, again: 1 }), all);
        assert_eq!(seen(View { calls: false, ready: 0, again: 2 }), [Kind::Again(0), Kind::Again(1)]);
        let mut picks = Picks::Drawn(Rng::new(1));
        let picked: std::collections::BTreeSet<u32> = (0..100).map(|_| picks.pick(3)).collect();
        assert_eq!(picked.len(), 3);
    }
}
