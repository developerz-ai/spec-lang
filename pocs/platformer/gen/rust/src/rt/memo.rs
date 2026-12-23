//! What is worked out once and kept: a constant's value, and of a function with `@memo(size: n)` the results that were
//! computed last, by its arguments and for each thread. Only a value is kept: what fails is computed again.

use super::R;
use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::sync::OnceLock;
use std::thread::LocalKey;

/// The value of a constant: the one that is kept, or else the one of `compute`.
pub fn once<T>(kept: &'static OnceLock<T>, compute: impl FnOnce() -> R<T>) -> R<&'static T> {
    if let Some(value) = kept.get() {
        return Ok(value);
    }
    let value = compute()?;
    Ok(kept.get_or_init(|| value))
}

#[derive(Debug)]
pub struct Memo<K, V> {
    size: usize,
    results: BTreeMap<K, V>,
    /// The arguments, the oldest first.
    order: VecDeque<K>,
}

impl<K: Ord + Clone, V: Clone> Memo<K, V> {
    /// One that keeps `size` results.
    pub const fn new(size: usize) -> Self {
        Memo { size, results: BTreeMap::new(), order: VecDeque::new() }
    }

    fn keep(&mut self, args: K, value: V) {
        // A call that `compute` made of the same arguments has kept them already.
        if self.results.insert(args.clone(), value).is_none() {
            self.order.push_back(args);
        }
        while self.order.len() > self.size {
            self.order.pop_front().map(|oldest| self.results.remove(&oldest));
        }
    }
}

/// The result kept for these arguments, or the one of `compute`. It may call the function itself.
pub fn kept<K: Ord + Clone, V: Clone>(
    memo: &'static LocalKey<RefCell<Memo<K, V>>>,
    args: K,
    compute: impl FnOnce() -> R<V>,
) -> R<V> {
    if let Some(value) = memo.with_borrow(|m| m.results.get(&args).cloned()) {
        return Ok(value);
    }
    let value = compute()?;
    memo.with_borrow_mut(|m| m.keep(args, value.clone()));
    Ok(value)
}
