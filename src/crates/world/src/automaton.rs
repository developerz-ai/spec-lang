//! What `re"..."` compiles to: a table, the same for the interpreter and every printed program, so no host language's
//! own patterns are ever asked. A text is read once, whatever the pattern.
//!
//! | Module | Does |
//! |---|---|
//! | [`parse`](mod@parse) | reads the core dialect into a tree |
//! | [`build`](mod@build) | the tree as states between which a choice is open, then as sets of them, then as the fewest |
//!
//! **The dialect.** A character stands for itself, but `\ . [ ] ( ) { } * + ? | ^ $`, which a `\` makes plain. `.` is
//! any character but a line feed. `[a-z_]` and `[^"]` are classes; `\d \w \s` are ASCII digits, `[0-9A-Za-z_]` and
//! `[ \t\n\r\x0B\x0C]`, in a class too; `\n \t \r \u{1F600}` are characters. `( )` groups, `|` chooses, and
//! `* + ? {m} {m,} {m,n}` repeat what is before them. `^` and `$` hold at the two ends of the text only. There is no
//! back-reference, no look-around, no lazy or possessive form, no flag: the pattern is a set of texts, and the only
//! question is whether a text is in it.

mod build;
mod parse;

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
    /// The byte of the pattern where it goes wrong.
    pub at: usize,
    pub what: String,
}

/// The most states a pattern may stand for, before and after equal ones are joined.
pub const MOST_STATES: usize = 10_000;

impl Automaton {
    pub fn compile(pattern: &str) -> Result<Automaton, PatternError> {
        build::build(&parse::parse(pattern)?)
    }

    /// Whether the whole of `text` is one of the pattern's.
    pub fn matches(&self, text: &str) -> bool {
        let mut state = 0;
        for c in text.chars() {
            let Some(class) = self.class(c) else { return false };
            let Some(next) = self.next.get(state).and_then(|row| row.get(class)) else { return false };
            state = usize::from(*next);
        }
        self.accept.get(state).copied().unwrap_or(false)
    }

    fn class(&self, c: char) -> Option<usize> {
        let c = u32::from(c);
        let i = self.classes.partition_point(|(_, last, _)| *last < c);
        self.classes.get(i).filter(|(first, ..)| *first <= c).map(|(.., class)| usize::from(*class))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn re(pattern: &str) -> Automaton {
        Automaton::compile(pattern).unwrap_or_else(|e| panic!("{pattern}: {} at {}", e.what, e.at))
    }

    #[test]
    fn a_pattern_takes_a_text_whole() {
        for (pattern, yes, no) in [
            ("a", &["a"][..], &["", "aa", "ba", "A"][..]),
            ("", &[""], &["a"]),
            ("^a+$", &["a", "aaa"], &["", "ab"]),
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
            ("a^b", &[], &["ab", "a^b"]),
            ("(^|x)a($|y)", &["a", "xa", "xay", "ay"], &["xxa", "ya"]),
            ("(^a|b)*", &["", "a", "ab", "bb", "abb"], &["ba", "aa"]),
        ] {
            let a = re(pattern);
            yes.iter().for_each(|t| assert!(a.matches(t), "{pattern} takes {t:?}"));
            no.iter().for_each(|t| assert!(!a.matches(t), "{pattern} does not take {t:?}"));
        }
    }

    #[test]
    fn what_is_not_of_the_dialect_is_refused_where_it_stands() {
        for (pattern, at) in [
            ("a**", 2),
            ("a+?", 2),
            ("a??", 2),
            ("*a", 0),
            ("a|+", 2),
            ("(a", 0),
            ("a)", 1),
            ("(?:a)", 1),
            ("(?=a)", 1),
            ("[]", 0),
            ("[^]", 0),
            ("[a", 0),
            ("[b-a]", 1),
            (r"[a-\d]", 3),
            (r"(a)\1", 3),
            (r"\b", 0),
            (r"\D", 0),
            (r"\u{D800}", 0),
            (r"\u{}", 0),
            ("a{2,1}", 1),
            ("a{", 1),
            ("a{,3}", 1),
            ("x{99999}", 1),
            ("^*", 1),
            ("a]", 1),
            ("}", 0),
            ("a\\", 1),
        ] {
            let e = Automaton::compile(pattern).err();
            assert_eq!(e.as_ref().map(|e| e.at), Some(at), "{pattern}: {e:?}");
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
            ("^^a$$", "a"),
            ("a^b", "c$d"),
        ] {
            assert_eq!(re(a), re(b), "{a} and {b}");
        }
        assert_ne!(re("a"), re("b"));
    }

    /// Patterns on which a search that tries one way after another never ends.
    #[test]
    fn no_pattern_makes_a_text_slow() {
        let long = "a".repeat(200_000);
        for pattern in ["(a|a)*b", "(a*)*b", "(a+)+$b", "(a|aa)+c", "a*a*a*a*a*b"] {
            assert!(!re(pattern).matches(&long));
        }
        assert!(re("(a*)*").matches(&long));
    }

    #[test]
    fn a_pattern_that_needs_too_many_states_is_refused() {
        let e = Automaton::compile("[ab]*a[ab]{20}").err();
        assert!(e.is_some_and(|e| e.what.contains("states")));
        assert_eq!(re("[ab]*a[ab]{10}").next.len(), 2048);
        assert!(Automaton::compile(&"(".repeat(5000)).is_err());
    }
}
