//! Lists of a length the type says, `u16[16]`: an index outside is a broken claim and no failure.

use super::{Halt, Int, R, stop};

pub fn at<T>(xs: &[T], i: Int) -> R<&T> {
    usize::try_from(i).ok().and_then(|i| xs.get(i)).ok_or_else(|| outside(xs.len(), i))
}

/// The item at an index of a place being written into.
pub fn item<T>(xs: &mut [T], i: Int) -> R<&mut T> {
    let size = xs.len();
    usize::try_from(i).ok().and_then(|i| xs.get_mut(i)).ok_or_else(|| outside(size, i))
}

fn outside(size: usize, i: Int) -> Halt {
    stop("E-CLAIM", format!("no item {i} in an array of {size}"))
}
