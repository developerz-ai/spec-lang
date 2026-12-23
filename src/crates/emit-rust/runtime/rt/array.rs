//! `Array[T, n]`, `[T; N]` in Rust: an index outside is a broken claim and no failure.

use super::{Halt, Int, R, stop};

pub fn at<T>(xs: &[T], i: Int) -> R<&T> {
    usize::try_from(i).ok().and_then(|i| xs.get(i)).ok_or_else(|| outside(xs.len(), i))
}

/// The item at an index of a place being written into.
pub fn item<T>(xs: &mut [T], i: Int) -> R<&mut T> {
    let size = xs.len();
    usize::try_from(i).ok().and_then(|i| xs.get_mut(i)).ok_or_else(|| outside(size, i))
}

/// The value everywhere.
pub fn filled<T: Clone, const N: usize>(x: T) -> [T; N] {
    std::array::from_fn(|_| x.clone())
}

/// The array of these items, which are as many as it has.
pub fn of<T, const N: usize>(xs: Vec<T>) -> R<[T; N]> {
    let size = xs.len();
    xs.try_into().map_err(|_| stop("E-CLAIM", format!("{size} items for an array of {N}")))
}

fn outside(size: usize, i: Int) -> Halt {
    stop("E-CLAIM", format!("no item {i} in an array of {size}"))
}
