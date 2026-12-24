//! What a trace hands to a parameter `own T`: a value of the ledger of `T`, which somebody owns, never one that was made
//! up.

use super::rng::Rng;
use super::{R, stop};

/// One of the values that a call has not taken yet, which it takes.
pub fn one<T>(left: &mut Vec<T>, rng: &mut Rng) -> R<T> {
    let at = rng.count(left.len() as u64);
    if at < left.len() { Ok(left.remove(at)) } else { Err(stop("E-GEN", "a value that nobody owns")) }
}

/// Whether somebody owns each of `values`, one owner each: a call that another run made may hand on what has ended in
/// this one.
pub fn has<T: PartialEq>(live: &[T], values: &[&T]) -> bool {
    let times = |v: &T| (live.iter().filter(|x| *x == v).count(), values.iter().filter(|x| **x == v).count());
    values.iter().map(|v| times(v)).all(|(owned, wanted)| owned >= wanted)
}
