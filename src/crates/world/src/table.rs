//! A sorted map whose copies share what they hold: a copy costs nothing, and a write to one of them copies one part and
//! the list of parts, never every entry.

use crate::list::with_room;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fmt;
use std::rc::Rc;

/// The most entries of a part.
const PART: usize = 128;

type Part<K, V> = Rc<Vec<(K, V)>>;

/// The entries ascend by their keys. No part is empty.
pub struct Table<K, V> {
    parts: Rc<Vec<Part<K, V>>>,
    len: usize,
}

/// Where a key is: its part and its place in that.
type Place = (usize, usize);

impl<K, V> Table<K, V> {
    /// Where it is in memory, as [`crate::List::address`].
    pub fn address(&self) -> usize {
        Rc::as_ptr(&self.parts).addr()
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// How many tables share the list of parts, this one with them: 1 when a write to it copies nothing whole.
    pub fn holders(&self) -> usize {
        Rc::strong_count(&self.parts)
    }

    pub fn iter(&self) -> impl DoubleEndedIterator<Item = (&K, &V)> {
        self.parts.iter().flat_map(|part| part.iter()).map(|(k, v)| (k, v))
    }

    pub fn keys(&self) -> impl DoubleEndedIterator<Item = &K> {
        self.iter().map(|(k, _)| k)
    }

    pub fn values(&self) -> impl DoubleEndedIterator<Item = &V> {
        self.iter().map(|(_, v)| v)
    }

    pub fn last(&self) -> Option<(&K, &V)> {
        self.parts.last()?.last().map(|(k, v)| (k, v))
    }

    /// The entry that has `n` others before it.
    pub fn nth(&self, mut n: usize) -> Option<(&K, &V)> {
        for part in self.parts.iter() {
            match part.get(n) {
                Some((k, v)) => return Some((k, v)),
                None => n -= part.len(),
            }
        }
        None
    }

    /// The entries from the first on whose key does not come before what is looked for. `comes_before` holds of the first
    /// keys and of no later one.
    pub fn beginning(&self, comes_before: impl Fn(&K) -> bool) -> impl Iterator<Item = (&K, &V)> {
        let part = self.parts.partition_point(|part| part.last().is_some_and(|(k, _)| comes_before(k)));
        let at = self.parts.get(part).map_or(0, |part| part.partition_point(|(k, _)| comes_before(k)));
        self.parts.iter().skip(part).flat_map(|part| part.iter()).skip(at).map(|(k, v)| (k, v))
    }
}

impl<K: Ord, V> Table<K, V> {
    /// Where `key` is, or where it would be.
    fn find(&self, key: &K) -> Result<Place, Place> {
        let part = self.parts.partition_point(|part| part.last().is_some_and(|(k, _)| k < key));
        let Some(entries) = self.parts.get(part) else {
            // After all others: at the end of the last part.
            return Err(self.parts.last().map_or((0, 0), |last| (part - 1, last.len())));
        };
        match entries.binary_search_by(|(k, _)| k.cmp(key)) {
            Ok(at) => Ok((part, at)),
            Err(at) => Err((part, at)),
        }
    }

    pub fn get(&self, key: &K) -> Option<&V> {
        let (part, at) = self.find(key).ok()?;
        Some(&self.parts.get(part)?.get(at)?.1)
    }

    pub fn contains_key(&self, key: &K) -> bool {
        self.find(key).is_ok()
    }
}

impl<K: Ord + Clone, V: Clone> Table<K, V> {
    pub fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        let (part, at) = self.find(key).ok()?;
        let part = Rc::make_mut(&mut self.parts).get_mut(part)?;
        Some(&mut Rc::make_mut(part).get_mut(at)?.1)
    }

    /// `key` has the value `v` from now on. What it had before.
    pub fn insert(&mut self, key: K, v: V) -> Option<V> {
        let (part, at) = match self.find(&key) {
            Ok(_) => return self.get_mut(&key).map(|old| std::mem::replace(old, v)),
            Err(place) => place,
        };
        self.len += 1;
        let parts = Rc::make_mut(&mut self.parts);
        let is_last = part + 1 >= parts.len();
        match parts.get_mut(part) {
            Some(entries) if entries.len() < PART => with_room(entries, 1).insert(at, (key, v)),
            // Keys that come in their order fill each part.
            Some(entries) if !(is_last && at == entries.len()) => {
                let entries = Rc::make_mut(entries);
                entries.insert(at, (key, v));
                let rest = entries.split_off(entries.len() / 2);
                parts.insert(part + 1, Rc::new(rest));
            }
            _ => parts.push(Rc::new(vec![(key, v)])),
        }
        None
    }

    /// What `key` had, which is gone. A part that gets short joins the next.
    pub fn remove(&mut self, key: &K) -> Option<V> {
        let (part, at) = self.find(key).ok()?;
        let parts = Rc::make_mut(&mut self.parts);
        let entries = Rc::make_mut(parts.get_mut(part)?);
        let (_, v) = entries.remove(at);
        self.len -= 1;
        let left = entries.len();
        if left == 0 {
            parts.remove(part);
        } else if parts.get(part + 1).is_some_and(|next| left + next.len() <= PART / 2) {
            let next = parts.remove(part + 1);
            Rc::make_mut(parts.get_mut(part)?).extend(next.iter().cloned());
        }
        Some(v)
    }

    /// Only the entries that `keep` holds of stay.
    pub fn retain(&mut self, keep: impl Fn(&K, &V) -> bool) {
        if !self.iter().all(|(k, v)| keep(k, v)) {
            *self = self.iter().filter(|(k, v)| keep(k, v)).map(|(k, v)| (k.clone(), v.clone())).collect();
        }
    }
}

impl<K, V> Clone for Table<K, V> {
    fn clone(&self) -> Self {
        Table { parts: self.parts.clone(), len: self.len }
    }
}

impl<K, V> Default for Table<K, V> {
    fn default() -> Self {
        Table { parts: Rc::default(), len: 0 }
    }
}

impl<K: fmt::Debug, V: fmt::Debug> fmt::Debug for Table<K, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map().entries(self.iter()).finish()
    }
}

/// A later value of a key replaces an earlier one.
impl<K: Ord, V> FromIterator<(K, V)> for Table<K, V> {
    fn from_iter<T: IntoIterator<Item = (K, V)>>(entries: T) -> Self {
        Table::from(entries.into_iter().collect::<BTreeMap<K, V>>())
    }
}

impl<K, V> From<BTreeMap<K, V>> for Table<K, V> {
    fn from(entries: BTreeMap<K, V>) -> Self {
        let len = entries.len();
        let mut entries = entries.into_iter();
        let parts = std::iter::from_fn(|| {
            let part: Vec<(K, V)> = entries.by_ref().take(PART).collect();
            (!part.is_empty()).then(|| Rc::new(part))
        });
        Table { parts: Rc::new(parts.collect()), len }
    }
}

impl<K: Ord + Clone, V: Clone> Extend<(K, V)> for Table<K, V> {
    fn extend<T: IntoIterator<Item = (K, V)>>(&mut self, entries: T) {
        entries.into_iter().for_each(|(k, v)| drop(self.insert(k, v)));
    }
}

impl<K: PartialEq, V: PartialEq> PartialEq for Table<K, V> {
    fn eq(&self, other: &Self) -> bool {
        self.len == other.len && (Rc::ptr_eq(&self.parts, &other.parts) || self.iter().eq(other.iter()))
    }
}

impl<K: Eq, V: Eq> Eq for Table<K, V> {}

impl<K: Ord, V: Ord> PartialOrd for Table<K, V> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<K: Ord, V: Ord> Ord for Table<K, V> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.iter().cmp(other.iter())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    fn same(table: &Table<u64, u64>, map: &BTreeMap<u64, u64>) {
        assert_eq!(table.len(), map.len());
        assert!(table.iter().eq(map.iter()));
        assert!(table.parts.iter().all(|p| !p.is_empty() && p.len() <= PART));
    }

    #[test]
    fn it_is_a_sorted_map() {
        let mut rng = Rng::new(7);
        let (mut table, mut map) = (Table::default(), BTreeMap::new());
        // It grows, then it shrinks.
        for (steps, of_ten) in [(3_000, 8), (6_000, 2)] {
            for _ in 0..steps {
                let key = rng.next_u64() % 2_000;
                if rng.next_u64() % 10 < of_ten {
                    let v = rng.next_u64();
                    assert_eq!(table.insert(key, v), map.insert(key, v));
                } else {
                    assert_eq!(table.remove(&key), map.remove(&key));
                }
                assert_eq!(table.get(&key), map.get(&key));
                let n = (rng.next_u64() % 2_000) as usize;
                assert_eq!(table.nth(n), map.iter().nth(n));
                assert_eq!(table.beginning(|k| *k < key).next(), map.range(key..).next());
            }
            same(&table, &map);
        }
        assert_eq!(table.last(), map.iter().next_back());
        table.retain(|k, _| k % 3 == 0);
        map.retain(|k, _| k % 3 == 0);
        same(&table, &map);
        for (k, v) in &map {
            assert_eq!(table.remove(k), Some(*v));
        }
        assert!(table.is_empty() && table.parts.is_empty());
    }

    #[test]
    fn a_copy_keeps_what_it_had() {
        let mut table: Table<u64, u64> = (0..1_000).map(|n| (n, n)).collect();
        assert_eq!(table.parts.len(), 1_000_usize.div_ceil(PART), "keys in their order fill each part");
        let before = table.clone();
        table.insert(500, 0);
        table.remove(&7);
        assert!(before.iter().all(|(k, v)| k == v) && before.len() == 1_000);
        assert_eq!((table.get(&500), table.get(&7), table.len()), (Some(&0), None, 999));
        let shared = |i: usize| Rc::ptr_eq(&table.parts[i], &before.parts[i]);
        assert_eq!((0..before.parts.len()).filter(|i| !shared(*i)).count(), 2, "only what was written is copied");
    }

    /// Who writes to a table that somebody else keeps leaves no room behind that nobody uses.
    #[test]
    fn a_copy_of_a_part_has_no_room_to_spare() {
        for size in [5, 100, 1_000] {
            let kept: Table<u64, u64> = (0..size).map(|n| (n, n)).collect();
            let mut table = kept.clone();
            table.insert(size, 0);
            let last = table.parts.last().map(|part| (part.len(), part.capacity()));
            assert!(last.is_some_and(|(len, room)| room == len), "{last:?} of {size}");
        }
    }
}
