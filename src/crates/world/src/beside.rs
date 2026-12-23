//! Where the second of two runs goes its own way. A law over two traces compares a run with another that begins in the
//! same world and is the first with a few of its choices left out, changed, or others added between them: two traces
//! drawn apart hardly ever look alike to anybody, and what such a law asks begins with that.

use crate::rng::Rng;

/// How often the second run goes its own way, at most.
const EDITS: u64 = 4;

/// What the second run does where the first makes a choice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Beside {
    #[default]
    Same,
    /// It does not make it.
    Without,
    /// It makes it with another argument.
    Changed,
}

/// What the second run does at one place.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Place {
    /// How many choices of its own it makes first.
    pub own: u32,
    pub then: Beside,
}

/// What the second run does at each of the `n` choices of the first, and behind the last: `below(4) + 1` times it goes
/// its own way, each time at the place `below(n + 1)`, by `below(4)`: 0 and 1 leave the choice out, 2 changes it, 3 adds
/// one before it. Behind the last it is always one more. A choice that is left out is not changed.
pub fn places(rng: &mut Rng, n: usize) -> Vec<Place> {
    let mut places = vec![Place::default(); n + 1];
    for _ in 0..=rng.below(EDITS) {
        let at = usize::try_from(rng.below(n as u64 + 1)).unwrap_or(n);
        let how = rng.below(4);
        let place = &mut places[at];
        match how {
            0 | 1 if at < n => place.then = Beside::Without,
            2 if at < n && place.then == Beside::Same => place.then = Beside::Changed,
            2 if at < n => {}
            _ => place.own += 1,
        }
    }
    places
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every way comes, never more than four at once, and nothing is left out where there is nothing.
    #[test]
    fn a_run_goes_its_own_way_a_few_times() {
        let mut seen = [0; 3];
        for seed in 0..200 {
            let places = places(&mut Rng::new(seed), 5);
            let count = |then| places.iter().filter(|p| p.then == then).count();
            let own: u32 = places.iter().map(|p| p.own).sum();
            let ways = count(Beside::Without) + count(Beside::Changed) + own as usize;
            assert!((1..=4).contains(&ways), "{places:?}");
            assert_eq!((places.len(), places[5].then), (6, Beside::Same));
            seen[0] += count(Beside::Without);
            seen[1] += count(Beside::Changed);
            seen[2] += own as usize;
        }
        assert!(seen[0] > seen[1] && seen.iter().all(|n| *n > 50), "{seen:?}");
        assert!(places(&mut Rng::new(1), 0)[0].own > 0);
    }
}
