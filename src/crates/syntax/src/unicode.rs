//! Character classes, matched the way the reference checker's regexes match them.

use crate::unicode_tables::{DIGIT, SPACE, WORD};

/// A class: its table, and its characters below 128 as bits. Almost all of a program is those.
struct Class {
    ascii: u128,
    table: &'static [(u32, u32)],
}

impl Class {
    const fn of(table: &'static [(u32, u32)]) -> Class {
        let mut ascii = 0;
        let mut c = 0;
        while c < 128 {
            let mut i = 0;
            while i < table.len() {
                if table[i].0 <= c && c <= table[i].1 {
                    ascii |= 1 << c;
                }
                i += 1;
            }
            c += 1;
        }
        Class { ascii, table }
    }

    fn has(&self, c: char) -> bool {
        let c = c as u32;
        if c < 128 {
            return self.ascii >> c & 1 == 1;
        }
        self.table
            .binary_search_by(|&(lo, hi)| {
                if hi < c {
                    std::cmp::Ordering::Less
                } else if lo > c {
                    std::cmp::Ordering::Greater
                } else {
                    std::cmp::Ordering::Equal
                }
            })
            .is_ok()
    }
}

const SPACES: Class = Class::of(SPACE);
const WORDS: Class = Class::of(WORD);
const DIGITS: Class = Class::of(DIGIT);

/// Python `\s`: what the grammar's `%ignore /\s+/` skips.
pub(crate) fn is_space(c: char) -> bool {
    SPACES.has(c)
}

fn is_superscript(c: char) -> bool {
    c == '²' || c == '³'
}

/// `NAME` start: `[^\W\d²³]`.
pub(crate) fn is_name_start(c: char) -> bool {
    WORDS.has(c) && !DIGITS.has(c) && !is_superscript(c)
}

/// `NAME` continuation: `(?:(?![²³])\w)`.
pub(crate) fn is_name_continue(c: char) -> bool {
    WORDS.has(c) && !is_superscript(c)
}

/// Whether the grammar reads all of it as one name; a word that the grammar keeps for itself is one here.
pub fn is_name(text: &str) -> bool {
    text.starts_with(is_name_start) && text.chars().all(is_name_continue)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bits say what the table says.
    #[test]
    fn an_ascii_character_is_in_a_class_as_the_table_has_it() {
        for class in [SPACES, WORDS, DIGITS] {
            for c in '\0'..'\u{100}' {
                let listed = class.table.iter().any(|(lo, hi)| (*lo..=*hi).contains(&u32::from(c)));
                assert_eq!(class.has(c), listed, "{c:?}");
            }
        }
    }

    #[test]
    fn classes_follow_python() {
        assert!(is_name_start('_'));
        assert!(is_name_start('µ'));
        assert!(is_name_start('½'), "No category is \\w and not \\d");
        assert!(!is_name_start('7'));
        assert!(!is_name_start('²'));
        assert!(is_name_continue('7'));
        assert!(!is_name_continue('³'));
        assert!(is_space('\u{1c}'), "Python counts the information separators as space");
        assert!(is_space('\u{3000}'));
        assert!(!is_space('\u{200b}'));
    }
}
