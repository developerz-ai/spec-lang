//! `Atomic[T]`: a place whose changes are one step each, in the order the program names. A clone is a place of its own,
//! which starts with what the other holds.

use super::{R, Show, fail};
use std::cmp;
use std::fmt::{self, Debug, Formatter};
use std::sync::atomic::{
    AtomicBool, AtomicI8, AtomicI16, AtomicI32, AtomicI64, AtomicU8, AtomicU16, AtomicU32, AtomicU64,
};

pub use std::sync::atomic::Ordering;

/// What the processor reads and writes in one step.
pub trait Held: Copy + Ord + Debug {
    type Cell: Debug;
    fn cell(self) -> Self::Cell;
    fn load(cell: &Self::Cell, order: Ordering) -> Self;
    fn store(cell: &Self::Cell, x: Self, order: Ordering);
    /// Whether `old` was there.
    fn replace(cell: &Self::Cell, old: Self, new: Self, order: Ordering) -> bool;
}

/// A word, which it also adds to.
pub trait Counts: Held {
    /// What was there; the sum goes on at the smallest value past the largest.
    fn add(cell: &Self::Cell, n: Self, order: Ordering) -> Self;
}

pub struct Atomic<T: Held>(T::Cell);

impl<T: Held> Atomic<T> {
    pub fn new(x: T) -> Self {
        Atomic(x.cell())
    }

    /// What it holds, for one beside whom nobody runs.
    pub fn get(&self) -> T {
        self.load(Ordering::Relaxed)
    }

    pub fn load(&self, order: Ordering) -> T {
        T::load(&self.0, order)
    }

    pub fn store(&mut self, x: T, order: Ordering) {
        T::store(&self.0, x, order);
    }

    /// Fails `Changed` where `old` is not there.
    pub fn replace_if(&mut self, old: T, new: T, order: Ordering) -> R<()> {
        if T::replace(&self.0, old, new, order) { Ok(()) } else { Err(fail("Changed", Vec::new())) }
    }

    /// Gives what was there.
    pub fn fetch_add(&mut self, n: T, order: Ordering) -> T
    where
        T: Counts,
    {
        T::add(&self.0, n, order)
    }
}

/// The order of the read where the exchange does not take place: it writes nothing.
fn unmet(order: Ordering) -> Ordering {
    match order {
        Ordering::SeqCst => Ordering::SeqCst,
        Ordering::Acquire | Ordering::AcqRel => Ordering::Acquire,
        _ => Ordering::Relaxed,
    }
}

macro_rules! held {
    ($($t:ty: $cell:ty),+) => {$(
        impl Held for $t {
            type Cell = $cell;
            fn cell(self) -> $cell {
                <$cell>::new(self)
            }
            fn load(cell: &$cell, order: Ordering) -> $t {
                cell.load(order)
            }
            fn store(cell: &$cell, x: $t, order: Ordering) {
                cell.store(x, order);
            }
            fn replace(cell: &$cell, old: $t, new: $t, order: Ordering) -> bool {
                cell.compare_exchange(old, new, order, unmet(order)).is_ok()
            }
        }
    )+};
}

macro_rules! counts {
    ($($t:ty),+) => {$(
        impl Counts for $t {
            fn add(cell: &Self::Cell, n: $t, order: Ordering) -> $t {
                cell.fetch_add(n, order)
            }
        }
    )+};
}

held!(
    bool: AtomicBool, u8: AtomicU8, u16: AtomicU16, u32: AtomicU32, u64: AtomicU64, i8: AtomicI8, i16: AtomicI16,
    i32: AtomicI32, i64: AtomicI64
);
counts!(u8, u16, u32, u64, i8, i16, i32, i64);

impl<T: Held> Clone for Atomic<T> {
    fn clone(&self) -> Self {
        Atomic::new(self.get())
    }
}

impl<T: Held> Debug for Atomic<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        self.get().fmt(f)
    }
}

impl<T: Held> PartialEq for Atomic<T> {
    fn eq(&self, other: &Self) -> bool {
        self.get() == other.get()
    }
}

impl<T: Held> Eq for Atomic<T> {}

impl<T: Held> PartialOrd for Atomic<T> {
    fn partial_cmp(&self, other: &Self) -> Option<cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl<T: Held> Ord for Atomic<T> {
    fn cmp(&self, other: &Self) -> cmp::Ordering {
        self.get().cmp(&other.get())
    }
}

impl<T: Held + Show> Show for Atomic<T> {
    fn show(&self) -> String {
        self.get().show()
    }
}
