//! Patterns over text, compiled to tables when the program was: the same answer in every language it is printed in, and
//! a text is read once.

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
        let at = self.classes.partition_point(|(_, last, _)| *last < c);
        let (_, _, class) = self.classes.get(at).filter(|(first, _, _)| *first <= c)?;
        Some(usize::from(self.next[state][usize::from(*class)]))
    }
}
