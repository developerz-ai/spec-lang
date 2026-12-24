//! Patterns over text, compiled to tables when the program was: the same answer in every language it is printed in, and
//! a text is read once.

use super::Show;
use std::cmp::Ordering;

/// `re"a+"`: a pattern as it is written, which is what makes two of them equal, and its automaton.
#[derive(Debug)]
pub struct Pattern {
    pub text: &'static str,
    pub automaton: Automaton,
}

/// A value of the language's `Regex`.
pub type Regex = &'static Pattern;

impl PartialEq for Pattern {
    fn eq(&self, other: &Pattern) -> bool {
        self.text == other.text
    }
}

impl Eq for Pattern {}

impl PartialOrd for Pattern {
    fn partial_cmp(&self, other: &Pattern) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Pattern {
    fn cmp(&self, other: &Pattern) -> Ordering {
        self.text.cmp(other.text)
    }
}

impl Show for Regex {
    fn show(&self) -> String {
        format!("re\"{}\"", self.text)
    }
}

/// A deterministic automaton over code points, which starts in state 0.
#[derive(Debug)]
pub struct Automaton {
    /// `(first, last, class)`, ascending. A code point outside all of them is no match.
    pub classes: &'static [(u32, u32, u16)],
    /// The next state, by state, by class.
    pub next: &'static [&'static [u16]],
    /// Whether a text may end here, by state.
    pub accept: &'static [bool],
}

impl Automaton {
    /// Whether the whole of `text` is one of the pattern's.
    pub fn matches(&self, text: &str) -> bool {
        let end = text.chars().try_fold(0, |state, c| self.step(state, u32::from(c)));
        end.is_some_and(|state| self.accept[state])
    }

    fn step(&self, state: usize, c: u32) -> Option<usize> {
        Some(usize::from(self.next[state][self.class(c)?]))
    }

    /// The class of a character; without one it is in no text of the pattern.
    pub fn class(&self, c: u32) -> Option<usize> {
        let at = self.classes.partition_point(|(_, last, _)| *last < c);
        self.classes.get(at).filter(|(first, _, _)| *first <= c).map(|(_, _, class)| usize::from(*class))
    }
}
