//! `@memo(size: n)`: the results of the last `n` calls of a `fn` that were worked out, by their arguments; the oldest
//! leaves first. Whoever fails has no result, so it is worked out again.

use std::collections::{BTreeMap, VecDeque};

#[derive(Debug)]
pub struct Memo<K, V> {
    size: u64,
    results: BTreeMap<K, V>,
    /// The arguments, the oldest first.
    order: VecDeque<K>,
}

impl<K: Ord + Clone, V: Clone> Memo<K, V> {
    /// One that keeps `size` results.
    pub const fn new(size: u64) -> Self {
        Memo { size, results: BTreeMap::new(), order: VecDeque::new() }
    }

    pub fn get(&self, args: &K) -> Option<&V> {
        self.results.get(args)
    }

    pub fn keep(&mut self, args: K, value: V) {
        // While it was worked out, a call with the same arguments may have kept it.
        if self.results.insert(args.clone(), value).is_none() {
            self.order.push_back(args);
        }
        while self.order.len() as u64 > self.size {
            self.order.pop_front().map(|oldest| self.results.remove(&oldest));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Memo;

    #[test]
    fn the_oldest_leaves_first_and_a_second_look_makes_nothing_younger() {
        let mut memo = Memo::new(2);
        memo.keep(1, "one");
        memo.keep(2, "two");
        assert_eq!(memo.get(&1), Some(&"one"));
        memo.keep(1, "one");
        memo.keep(3, "three");
        assert_eq!((memo.get(&1), memo.get(&2), memo.get(&3)), (None, Some(&"two"), Some(&"three")));
    }
}
