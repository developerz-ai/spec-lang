//! What `re"..."` compiles to: a table, the same for the interpreter and every printed program, so no host language's
//! own patterns are ever asked. A text is read once, whatever the pattern.
//!
//! | Module | Does |
//! |---|---|
//! | [`parse`](mod@parse) | reads the core dialect into a tree |
//! | [`strange`] | what other dialects have and this one does not, by its name there |
//! | [`build`](mod@build) | the tree as places between which a choice is open, then as sets of them, then as the fewest |
//! | [`joined`] | the table of what several patterns say together |
//!
//! **The dialect.** A character stands for itself, but `\ . [ ] ( ) { } * + ? | ^ $`, which a `\` makes plain. `.` is
//! any character but a line feed. `[a-z_]` and `[^"]` are classes; `\d \w \s` are ASCII digits, `[0-9A-Za-z_]` and
//! `[ \t\n\r\x0B\x0C]`, in a class too; `\n \t \r \u{1F600}` are characters. `( )` groups, `|` chooses, and
//! `* + ? {m} {m,} {m,n}` repeat what is before them. The pattern is a set of texts, and the only question is whether a
//! text is in it: so there is no sign for the ends of the text, no back-reference, no look-around, no lazy or possessive
//! form and no flag.

mod build;
mod joined;
mod parse;
mod strange;

use std::ops::Range;

/// A deterministic automaton over code points. It starts in state 0 and takes a text whole.
///
/// Two patterns for the same set of texts compile to the same table: it has the fewest states, numbered as they are
/// first met row by row, and the fewest classes, numbered as their first code points ascend.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Automaton {
    /// `(first, last, class)`, ascending. A code point outside all of them ends the run without a match.
    pub classes: Vec<(u32, u32, u16)>,
    /// The next state, by state, by class.
    pub next: Vec<Vec<u16>>,
    /// Whether a text may end here, by state.
    pub accept: Vec<bool>,
}

/// Why a pattern does not compile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatternError {
    /// The bytes of the pattern where it goes wrong.
    pub at: Range<usize>,
    pub what: String,
    /// What to write instead of these bytes, where that says the same.
    pub instead: Option<(Range<usize>, String)>,
    /// What it takes to say the same.
    pub note: Option<&'static str>,
    /// Whether it is a set of texts like others, and only this toolchain does not know which.
    pub unknown: bool,
}

impl PatternError {
    fn new(at: Range<usize>, what: impl Into<String>) -> PatternError {
        PatternError { at, what: what.into(), instead: None, note: None, unknown: false }
    }

    fn instead(self, by: impl Into<String>) -> PatternError {
        PatternError { instead: Some((self.at.clone(), by.into())), ..self }
    }

    fn note(self, note: &'static str) -> PatternError {
        PatternError { note: Some(note), ..self }
    }
}

/// The most states a pattern may stand for: places, of which each character that is written has one, a repeated one as
/// often as `{m,n}` says; and sets of these places that a text can be in at once. Part of the language: more is refused.
pub const MOST_STATES: usize = 10_000;

impl Automaton {
    pub fn compile(pattern: &str) -> Result<Automaton, PatternError> {
        build::build(pattern, &parse::parse(pattern)?)
    }

    /// Whether the whole of `text` is one of the pattern's.
    pub fn matches(&self, text: &str) -> bool {
        text.chars().try_fold(0, |state, c| self.step(state, c)).is_some_and(|state| self.ends(state))
    }

    /// The states that `text` goes through, the first included. `None`: it is not one of the pattern's.
    pub fn states(&self, text: &[char]) -> Option<Vec<usize>> {
        let mut states = vec![0];
        for c in text {
            states.push(self.step(*states.last()?, *c)?);
        }
        self.ends(*states.last()?).then_some(states)
    }

    /// Whether a text may end in this state.
    pub fn ends(&self, state: usize) -> bool {
        self.accept.get(state).copied().unwrap_or(false)
    }

    fn step(&self, state: usize, c: char) -> Option<usize> {
        self.next.get(state)?.get(self.class(c)?).map(|next| usize::from(*next))
    }

    pub fn class(&self, c: char) -> Option<usize> {
        let c = u32::from(c);
        let i = self.classes.partition_point(|(_, last, _)| *last < c);
        self.classes.get(i).filter(|(first, ..)| *first <= c).map(|(.., class)| usize::from(*class))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn re(pattern: &str) -> Automaton {
        Automaton::compile(pattern).unwrap_or_else(|e| panic!("{pattern}: {} at {:?}", e.what, e.at))
    }

    #[test]
    fn a_pattern_takes_a_text_whole() {
        for (pattern, yes, no) in [
            ("a", &["a"][..], &["", "aa", "ba", "A"][..]),
            ("", &[""], &["a"]),
            ("a|bc|", &["a", "bc", ""], &["b", "abc"]),
            ("[^@ ]+@[^@ ]+", &["a@b", "é@中"], &["@b", "a@", "a@b@c", "a b@c"]),
            (r"\d{2,3}-\w?", &["12-", "123-_"], &["1-", "1234-", "12-é", "٣٣-"]),
            ("(ab){2}(c{0,1}){3}", &["abab", "ababccc"], &["ab", "ababcccc"]),
            (".", &["a", "\r", "😀"], &["\n", "", "ab"]),
            (r"[\n.]", &["\n", "."], &["a"]),
            (r"\s", &[" ", "\t", "\n", "\u{B}", "\u{C}", "\r"], &["\u{8}", "\u{E}", "\u{85}", "\u{A0}"]),
            (r"[a\-c]", &["a", "-", "c"], &["b"]),
            (r"[-a]|[b-]", &["a", "b", "-"], &["c"]),
            (r"\u{1F600}[\u{E9}-\u{EB}]", &["😀ê"], &["😀e"]),
            (r"\{\}\.\\", &[r"{}.\"], &[r"{}a\"]),
            (r"\^[$^]\$[^^]", &["^^$a", "^$$$"], &["^^$^", "^a$a"]),
            (".*x.*", &["x", "axb"], &["", "ab", "a\nx"]),
        ] {
            let a = re(pattern);
            yes.iter().for_each(|t| assert!(a.matches(t), "{pattern} takes {t:?}"));
            no.iter().for_each(|t| assert!(!a.matches(t), "{pattern} does not take {t:?}"));
        }
    }

    #[test]
    fn what_is_not_of_the_dialect_is_refused_where_it_stands() {
        for (pattern, at) in [
            ("a**", 2..3),
            ("*a", 0..1),
            ("a|+", 2..3),
            ("(a", 0..1),
            ("a)", 1..2),
            ("[]", 0..2),
            ("[^]", 0..3),
            ("[a", 0..1),
            ("[b-a]", 1..4),
            (r"[a-\d]", 3..5),
            (r"\u{D800}", 0..8),
            (r"\u{}", 0..4),
            (r"\y", 0..2),
            ("a{2,1}", 1..6),
            ("a{", 1..2),
            ("x{99999}", 1..8),
            ("a]", 1..2),
            ("}", 0..1),
            ("a\\", 1..2),
        ] {
            let e = Automaton::compile(pattern).err();
            assert_eq!(e.as_ref().map(|e| e.at.clone()), Some(at), "{pattern}: {e:?}");
        }
    }

    /// One table for one set of texts, however it is written.
    #[test]
    fn equal_sets_have_equal_tables() {
        for (a, b) in [
            ("aa*", "a+"),
            ("(a|b)", "[ab]"),
            ("[a-c]", "a|b|c"),
            ("(a*)*", "a*"),
            ("x|x", "x"),
            ("a{0}", ""),
            ("(a|ab)(c|bcd)", "ac|abcd|abc|abbcd"),
        ] {
            assert_eq!(re(a), re(b), "{a} and {b}");
        }
        assert_ne!(re("a"), re("b"));
    }

    /// Patterns on which a search that tries one way after another never ends.
    #[test]
    fn no_pattern_makes_a_text_slow() {
        let long = "a".repeat(200_000);
        for pattern in ["(a|a)*b", "(a*)*b", "(a+)+b", "(a|aa)+c", "a*a*a*a*a*b"] {
            assert!(!re(pattern).matches(&long));
        }
        assert!(re("(a*)*").matches(&long));
    }

    #[test]
    fn a_pattern_that_needs_too_many_states_names_what_takes_them() {
        for (pattern, at, says) in [
            ("(a|b)*a(a|b){20}", 7..16, "`(a|b){20}` takes them, and `{12}` would fit"),
            ("x+([ab]*a[ab]{4,20})+", 9..19, "`[ab]{4,20}` takes them"),
            ("(a{500}b{1,2}){40}", 0..18, "`(a{500}b{1,2}){40}` takes them, and `{19}` would fit"),
            ("a{1000}b{1000}c{1000}d{1000}(e{1000}){7}", 28..40, "`(e{1000}){7}` takes them, and `{5}` would fit"),
        ] {
            let e = Automaton::compile(pattern).err();
            assert!(e.as_ref().is_some_and(|e| e.at == at && e.what.contains(says)), "{pattern}: {e:?}");
        }
        assert_eq!(re("[ab]*a[ab]{10}").next.len(), 2048);
        assert!(Automaton::compile(&"(".repeat(5000)).is_err());
        let written_out = Automaton::compile(&"abcdefghij".repeat(1001)).err();
        assert!(written_out.is_some_and(|e| e.at == (0..10_010) && e.what.contains("10000 states")));
    }
}
