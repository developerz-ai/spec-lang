//! How much a check may take, counted and never timed: the same certificate
//! gets the same answer on every machine.

use crate::fault::Fault;

/// The most a [`crate::Branch`] may take before it refuses with
/// [`Fault::Budget`]. That refusal means *not checked*: with more, the
/// certificate may turn out right or wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budget {
    /// Bounds the memory. [`crate::Bank::add`] takes one for the term, one for
    /// each argument, and one for each loose variable of each argument.
    pub cells: u64,
    /// Bounds the time. Each pass of equality reasoning, and each sum, takes
    /// one for each term it goes through and one for each of its arguments.
    pub visits: u64,
}

impl Default for Budget {
    /// 2^20 cells and 2^22 visits.
    fn default() -> Budget {
        Budget { cells: 1 << 20, visits: 1 << 22 }
    }
}

/// Takes `cost` from what is left, or refuses.
pub(crate) fn spend(left: &mut u64, cost: usize) -> Result<(), Fault> {
    let cost = u64::try_from(cost).map_err(|_| Fault::Budget)?;
    *left = left.checked_sub(cost).ok_or(Fault::Budget)?;
    Ok(())
}
