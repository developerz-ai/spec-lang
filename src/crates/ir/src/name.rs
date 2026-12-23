//! A name the program gives something: a local, a parameter, a field.

use std::borrow::Borrow;
use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::ops::Deref;
use std::sync::{Mutex, PoisonError};

/// A name. Each text is one name, kept once and for good: two names are compared as quickly as two numbers, and given on
/// without a copy. A process keeps every name it has met, which for a program is as many as it has different words.
#[derive(Clone, Copy)]
pub struct Name(&'static str);

static MET: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());

impl Name {
    pub fn new(text: &str) -> Name {
        let mut met = MET.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(name) = met.get(text) {
            return Name(name);
        }
        let name: &'static str = Box::leak(Box::from(text));
        met.insert(name);
        Name(name)
    }

    pub fn as_str(self) -> &'static str {
        self.0
    }
}

impl From<&str> for Name {
    fn from(text: &str) -> Self {
        Name::new(text)
    }
}

impl From<&String> for Name {
    fn from(text: &String) -> Self {
        Name::new(text)
    }
}

impl From<String> for Name {
    fn from(text: String) -> Self {
        Name::new(&text)
    }
}

impl Deref for Name {
    type Target = str;

    fn deref(&self) -> &str {
        self.0
    }
}

impl AsRef<str> for Name {
    fn as_ref(&self) -> &str {
        self.0
    }
}

impl Borrow<str> for Name {
    fn borrow(&self) -> &str {
        self.0
    }
}

impl PartialEq for Name {
    fn eq(&self, other: &Name) -> bool {
        std::ptr::eq(self.0, other.0)
    }
}

impl Eq for Name {}

/// By the text, as a `String` is.
impl Ord for Name {
    fn cmp(&self, other: &Name) -> Ordering {
        if self == other { Ordering::Equal } else { self.0.cmp(other.0) }
    }
}

impl PartialOrd for Name {
    fn partial_cmp(&self, other: &Name) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Hash for Name {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

impl PartialEq<str> for Name {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}

impl PartialEq<&str> for Name {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}

impl PartialEq<String> for Name {
    fn eq(&self, other: &String) -> bool {
        self.0 == other
    }
}

impl PartialEq<Name> for String {
    fn eq(&self, other: &Name) -> bool {
        self == other.0
    }
}

impl PartialEq<Name> for &str {
    fn eq(&self, other: &Name) -> bool {
        *self == other.0
    }
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(self.0)
    }
}

impl fmt::Debug for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.0, f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_one_name_however_it_comes() {
        let (a, b) = (Name::new("tasks"), Name::from(String::from("ta") + "sks"));
        assert_eq!(a, b);
        assert!(std::ptr::eq(a.as_str(), b.as_str()));
        assert_ne!(a, Name::new("task"));
        assert_eq!(Name::new(""), Name::new(""));
        assert!(Name::new("b") < Name::new("ba") && Name::new("Z") < Name::new("a"));
    }

    /// Of many threads that meet a text at once, one keeps it.
    #[test]
    fn threads_meet_the_same_name() {
        let met: Vec<Name> = std::thread::scope(|s| {
            let each: Vec<_> = (0..8).map(|_| s.spawn(|| Name::new("met_by_all"))).collect();
            each.into_iter().map(|t| t.join().unwrap()).collect()
        });
        assert!(met.iter().all(|n| *n == met[0]));
    }
}
