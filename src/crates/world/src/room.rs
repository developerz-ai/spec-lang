//! How large a value gets before its evaluation stops. One that is made of two of itself, again and again, takes all
//! memory long before the steps of an evaluation run out; one that only points at itself twice takes none, and whoever
//! compares or prints it never comes to an end.

use std::collections::HashMap;
use std::hash::Hash;
use std::rc::{Rc, Weak};

/// The most bytes of a text or of `Bytes`: 64 MiB.
pub const LONGEST: usize = 1 << 26;
/// The most items of a collection: as many as the longest range has that is made a list.
pub const MOST_ITEMS: usize = 10_000_001;
/// The most values that one of a type that nests in itself is made of, each counted as often as it is reached.
pub const MOST_PARTS: u64 = 10_000_000;
/// Why there is no such value.
pub const TOO_MANY_PARTS: &str = "a value of more than ten million parts";

/// The steps that a copy of a value of this size costs beside the one of its expression, or why there is no such value.
pub fn cost(size: usize, is_text: bool) -> Result<u64, &'static str> {
    match is_text {
        true if size > LONGEST => Err("a text of more than 64 MiB"),
        false if size > MOST_ITEMS => Err("a collection of more than ten million items"),
        _ => Ok(size as u64 / 8),
    }
}

/// The bytes of `parts` texts with a separator between them, `all` bytes together.
pub fn joined(parts: usize, all: usize, separator: &str) -> usize {
    all.saturating_add(separator.len().saturating_mul(parts.saturating_sub(1)))
}

/// The bytes of `text` with `new` for each `old`, which is not empty.
pub fn replaced(text: &str, old: &str, new: &str) -> usize {
    let found = text.matches(old).count();
    (text.len() - found * old.len()).saturating_add(found.saturating_mul(new.len()))
}

/// What is known of shared values, by where each lies and by `K`. An entry speaks of the very value that was looked at:
/// while it is there no other can lie in its place, and whoever changes one changes a copy or moves it away
/// (`Rc::make_mut`).
#[derive(Debug)]
pub struct Known<K, V: ?Sized, T> {
    of: HashMap<(*const V, K), (Weak<V>, T)>,
    /// How many there may be before those of values that are gone are thrown out.
    room: usize,
}

impl<K, V: ?Sized, T> Default for Known<K, V, T> {
    fn default() -> Self {
        Known { of: HashMap::new(), room: 0 }
    }
}

impl<K: Eq + Hash, V: ?Sized, T: Copy> Known<K, V, T> {
    pub fn get(&self, v: &Rc<V>, k: K) -> Option<T> {
        self.of.get(&(Rc::as_ptr(v), k)).filter(|(there, _)| there.strong_count() > 0).map(|(_, known)| *known)
    }

    pub fn keep(&mut self, v: &Rc<V>, k: K, known: T) {
        if self.of.len() >= self.room {
            self.of.retain(|_, (there, _)| there.strong_count() > 0);
            self.room = 2 * self.of.len() + 64;
        }
        self.of.insert((Rc::as_ptr(v), k), (Rc::downgrade(v), known));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_known_is_forgotten_with_the_value_and_with_a_change() {
        let mut known = Known::default();
        let mut value = Rc::new(vec![1]);
        known.keep(&value, 'a', 7);
        assert_eq!(
            [known.get(&value, 'a'), known.get(&value.clone(), 'a'), known.get(&value, 'b')],
            [Some(7), Some(7), None]
        );
        // Nobody else has it, so it is changed as it is; and somebody else has it, so a copy is.
        Rc::make_mut(&mut value)[0] = 2;
        assert_eq!(known.get(&value, 'a'), None);
        known.keep(&value, 'a', 8);
        let same = value.clone();
        Rc::make_mut(&mut value)[0] = 3;
        assert_eq!([known.get(&value, 'a'), known.get(&same, 'a')], [None, Some(8)]);
        drop(same);
        // No other value gets its place while the entry is there, and entries go when there are many.
        for n in 0..1000 {
            let other = Rc::new(vec![n]);
            assert_eq!(known.get(&other, 'a'), None);
            known.keep(&other, 'a', 9);
        }
        assert!(known.of.len() <= 65, "{} are kept", known.of.len());
    }
}
