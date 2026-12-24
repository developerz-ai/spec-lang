//! `"{xs.join(", ")}"` of Python and JavaScript: a text inside the braces of a text.

use super::super::Parser;
use super::super::nearest::Guess;
use crate::span::{Span, to_u32};
use crate::token::{Punct, TokenKind};
use std::ops::Range;

/// What a name for the value may be, where the program does not say it already.
const NAMES: [&str; 3] = ["part", "shown", "part_of_it"];

/// Words behind which a value is worked out only sometimes, so that nothing may be worked out before them.
const SOMETIMES: [&str; 8] = ["and", "else", "for", "implies", "match", "or", "then", "while"];

impl Parser<'_> {
    /// The error at the cursor, if it comes from a text that ended at the first quote inside its braces.
    pub(super) fn text_in_a_text(&self) -> Option<Guess> {
        let (at, value, end) = (self.trail.start..=self.pos).rev().find_map(|i| {
            let token = self.nth(i);
            let (value, end) = self.is_text(i).then(|| with_a_text_inside(self.src, token.span.lo as usize))??;
            (self.tok().span.lo as usize <= end).then_some((i, value, end))
        })?;
        let help =
            "a text ends at the next quote, also inside its braces: name the value before it, and write `{part}`";
        let Some(name) = NAMES.into_iter().find(|name| !self.src.contains(name)) else { return Some(Guess::say(help)) };
        let says = self.src.get(value.clone())?.to_string();
        let span = |r: Range<usize>| Span { lo: to_u32(r.start), hi: to_u32(r.end), ..self.nth(at).span };
        let first = self.statement_of(at);
        let is_plain = !(first..at).any(|i| {
            self.nth(i).kind == TokenKind::Punct(Punct::FatArrow) || SOMETIMES.contains(&self.text_of(self.nth(i)))
        });
        // `it` is of the lambda around the text.
        if !is_plain || says.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == "it") {
            return Some(Guess::say(help));
        }
        if first > self.trail.start {
            let before = self.nth(first).span;
            // On a line of its own, where the statement has one.
            let apart = self.margin_of(first).map_or(" ".to_string(), |margin| format!("\n{}", " ".repeat(margin)));
            let named = format!("let {name} = {says};{apart}");
            return Some(Guess::edit(
                help,
                vec![(Span { hi: before.lo, ..before }, named), (span(value), name.into())],
            ));
        }
        let is_body = (first..at).any(|i| self.text_of(self.nth(i)) == "fn")
            && at.checked_sub(1).is_some_and(|i| self.nth(i).kind == TokenKind::Punct(Punct::Eq))
            && self.src.get(end..end + 1) == Some(";");
        if !is_body {
            return Some(Guess::say(help));
        }
        let lo = self.nth(at).span.lo as usize;
        let (open, close) = (format!("{{ let {name} = {says}; return "), " }".to_string());
        let edits = vec![(span(lo..lo), open), (span(value), name.into()), (span(end + 1..end + 1), close)];
        Some(Guess::edit(help, edits))
    }

    fn is_text(&self, i: usize) -> bool {
        self.nth(i).kind == TokenKind::Text
    }
}

/// Of the text at `lo`, the first value in braces that has a text of its own, and where the whole text ends.
fn with_a_text_inside(src: &str, lo: usize) -> Option<(Range<usize>, usize)> {
    let line = src.get(lo..)?.lines().next()?;
    let mut chars = line.char_indices().skip_while(|(_, c)| *c != '"').skip(1);
    let mut found = None;
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => _ = chars.next(),
            '"' => return Some((found?, lo + i + 1)),
            '{' => {
                let (mut depth, mut quotes) = (1, 0);
                let end = loop {
                    let (j, c) = chars.next()?;
                    match c {
                        '\\' => _ = chars.next(),
                        '"' => quotes += 1,
                        '{' if quotes % 2 == 0 => depth += 1,
                        '}' if quotes % 2 == 0 => depth -= 1,
                        _ => {}
                    }
                    if depth == 0 {
                        break j;
                    }
                };
                if quotes > 0 && found.is_none() {
                    found = Some(lo + i + 1..lo + end);
                }
            }
            _ => {}
        }
    }
    None
}
