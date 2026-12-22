//! What a red `assert` saw: the values that made it false. An evaluator keeps them while it judges the condition, so that
//! nothing runs twice and each value is what it was then.

use crate::{Diag, Severity};
use spec_lang_syntax::Span;

/// Longer values are cut to so many characters.
const LONGEST: usize = 200;

/// A part of a condition that made it what it is, with values of an evaluator.
#[derive(Clone, Debug)]
pub struct Seen<V> {
    pub part: Span,
    pub was: Was<V>,
}

/// The same for a reader, the values in source form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saw {
    /// `n < 2`; `None` when it is the whole condition.
    pub part: Option<String>,
    pub was: Was<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Was<V> {
    /// Both sides of a comparison: `2 < 2`.
    Compared { left: V, sign: &'static str, right: V },
    /// The item at which an `.all` or an `.any` stopped, and what its function said of it.
    Item { item: V, holds: bool },
    /// What an `.is(..)` looked at.
    LookedAt(V),
    /// Any other condition.
    Held(bool),
}

impl Was<String> {
    /// The values as a reader gets them: long ones cut, with their size.
    pub(crate) fn cut(&self) -> Was<String> {
        match self {
            Was::Compared { left, sign, right } => {
                let alike = left.chars().zip(right.chars()).take_while(|(l, r)| l == r).count();
                // Two that begin alike are shown from shortly before they part.
                let from = if alike < LONGEST / 2 { 0 } else { alike - LONGEST / 4 };
                Was::Compared { left: cut(left, from), sign, right: cut(right, from) }
            }
            Was::Item { item, holds } => Was::Item { item: cut(item, 0), holds: *holds },
            Was::LookedAt(value) => Was::LookedAt(cut(value, 0)),
            Was::Held(holds) => Was::Held(*holds),
        }
    }
}

fn cut(text: &str, from: usize) -> String {
    let size = text.chars().count();
    if size <= LONGEST {
        return text.to_string();
    }
    let before = if from > 0 { "... " } else { "" };
    let after = if from + LONGEST < size { " ..." } else { "" };
    let shown: String = text.chars().skip(from).take(LONGEST).collect();
    format!("{before}{shown}{after} ({size} characters)")
}

impl Saw {
    /// `found 2 < 2`, or `n < 2: 2 < 2` of a part.
    pub fn line(&self) -> String {
        let (found, says) = match self.was.cut() {
            Was::Compared { left, sign, right } => ("found ", format!("{left} {sign} {right}")),
            Was::Item { item, holds } => ("", format!("{holds} for {item}")),
            Was::LookedAt(value) => ("found ", value),
            Was::Held(holds) => ("", holds.to_string()),
        };
        self.part.as_ref().map_or_else(|| format!("{found}{says}"), |part| format!("{part}: {says}"))
    }
}

impl Diag {
    /// The `assert` of a condition that is false, for what was `seen`. `text` is what the source has at a place.
    pub fn assert_failed<'s, V>(
        condition: Span,
        seen: Vec<Seen<V>>,
        text: impl Fn(Span) -> &'s str,
        show: impl Fn(&V) -> String,
    ) -> Diag {
        let d = Diag::new(Severity::Failure, "F-TEST", format!("assert {} is false", text(condition)));
        let mut d = d.with_span(condition);
        for Seen { part, was } in seen {
            let whole = part == condition;
            let was = match was {
                Was::Compared { left, sign: "==", right } if whole => {
                    d = d.with_expected(show(&right), show(&left));
                    continue;
                }
                Was::Held(_) if whole => continue,
                Was::Compared { left, sign, right } => Was::Compared { left: show(&left), sign, right: show(&right) },
                Was::Item { item, holds } => Was::Item { item: show(&item), holds },
                Was::LookedAt(value) => Was::LookedAt(show(&value)),
                Was::Held(holds) => Was::Held(holds),
            };
            d.saw.push(Saw { part: (!whole).then(|| text(part).to_string()), was });
        }
        d
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(left: &str, right: &str) -> String {
        let was = Was::Compared { left: left.to_string(), sign: "==", right: right.to_string() };
        Saw { part: None, was }.line()
    }

    #[test]
    fn a_long_value_says_its_size() {
        let whole = "é".repeat(LONGEST);
        assert_eq!(line(&whole, "e"), format!("found {whole} == e"));
        let longer = format!("{whole}é");
        assert_eq!(line(&longer, "e"), format!("found {whole} ... (201 characters) == e"));
    }

    /// Of two long values that differ late, the first characters would show the same twice.
    #[test]
    fn two_that_begin_alike_are_shown_where_they_part() {
        let alike = "a".repeat(1000);
        let (left, right) = (format!("{alike}b"), format!("{alike}c{alike}"));
        let near = "a".repeat(LONGEST / 4);
        let more = "a".repeat(LONGEST - LONGEST / 4 - 1);
        let should = format!("found ... {near}b (1001 characters) == ... {near}c{more} ... (2001 characters)");
        assert_eq!(line(&left, &right), should);
    }
}
