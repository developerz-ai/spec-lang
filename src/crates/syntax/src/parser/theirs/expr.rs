//! Values as other languages write them: `n ** 2`, `xs[1:3]`, `[x * 2 for x in xs]`, `if c { a } else { b }`.

use super::super::Parser;
use super::super::nearest::Guess;
use crate::span::Span;
use crate::token::Punct::{Colon, Comma, Dot, FatArrow, LBrace, LBracket, LParen, RBrace, RBracket, RParen};
use crate::token::Punct::{Semi, Star};
use crate::token::{TokenKind, is_reserved};

impl Parser<'_> {
    pub(super) fn value_of_another_language(&self, prev: usize) -> Option<Vec<Guess>> {
        let some = |guess: Option<Guess>| guess.map(Guess::or_said);
        match self.kind_at(self.pos) {
            TokenKind::Punct(Star) if self.is_at(prev, Star) && self.joined(prev) => {
                let both = self.nth(prev).span.to(self.nth(self.pos).span);
                some(Some(Guess::edit("a power is `n ^ 2`", vec![(both, "^".into())])))
            }
            TokenKind::Punct(Colon) => some(self.slice(self.pos)),
            // `xs[n:]` begins like an argument that is named.
            TokenKind::Punct(RBracket) if self.is_at(prev, Colon) => some(self.slice(prev)),
            TokenKind::Punct(Comma) => some(self.two_values()),
            TokenKind::Punct(LBrace) => self.choice_in_braces(),
            TokenKind::Punct(LParen) if self.word_at(prev) == "for" && self.is_at(self.pos + 2, Comma) => {
                Some(vec![Guess::say("a `for` names one thing: `for e in m.entries { .. }` has `e.key` and `e.value`")])
            }
            TokenKind::Num if self.is_at(prev, Dot) => {
                Some(vec![Guess::say("a `match` takes a pair apart: `match p { (a, b) => a; }`")])
            }
            TokenKind::Text => some(self.name_in_quotes(prev)),
            TokenKind::Word => match self.word_at(self.pos) {
                "for" => some(self.comprehension()),
                "as" => self.cast(prev),
                "if" if !self.is_at(prev, FatArrow) && self.in_a_match(self.pos) => Some(vec![Guess::say(
                    "an arm has no condition: a range is a pattern, `2..=9 => 1;`, and `_ => if c then a else b;` asks",
                )]),
                _ => None,
            },
            _ => None,
        }
    }

    /// The bracket that is open at token `at`.
    fn around(&self, at: usize) -> Option<usize> {
        let mut depth = 0;
        (self.trail.start..at).rev().find(|&i| {
            match self.kind_at(i) {
                TokenKind::Punct(RParen | RBracket | RBrace) => depth += 1,
                TokenKind::Punct(LParen | LBracket | LBrace) => depth -= 1,
                _ => {}
            }
            depth < 0
        })
    }

    /// The tokens `from..to` as what stands before a dot.
    fn before_a_dot(&self, from: usize, to: usize) -> String {
        let mut depth = 0;
        let is_whole = (from..to).all(|i| {
            match self.kind_at(i) {
                TokenKind::Punct(LParen | LBracket | LBrace) => depth += 1,
                TokenKind::Punct(RParen | RBracket | RBrace) => depth -= 1,
                TokenKind::Word => return depth > 0 || !is_reserved(self.word_at(i)),
                kind => return depth > 0 || kind == TokenKind::Punct(Dot),
            }
            true
        });
        let text = self.text_between(from, to - 1);
        if is_whole { text.to_string() } else { format!("({text})") }
    }

    /// `xs[1:3]`, `xs[1:]`, `xs[:3]`.
    fn slice(&self, colon: usize) -> Option<Guess> {
        let open = self.around(colon).filter(|&open| self.is_at(open, LBracket) && open > self.trail.start)?;
        let close = self.closing(open)?;
        let is_type = self.word_at(open - 1).starts_with(char::is_uppercase);
        let is_index =
            !self.word_at(open - 1).is_empty() || self.is_at(open - 1, RParen) || self.is_at(open - 1, RBracket);
        if is_type || !is_index || (colon + 1..close).any(|i| self.is_at(i, Colon)) {
            return None;
        }
        let from = (colon > open + 1).then(|| self.text_between(open + 1, colon - 1));
        let to = (colon + 1 < close).then(|| self.text_between(colon + 1, close - 1));
        let number = |text: &str| text.parse::<u32>().ok();
        let ours = match (from, to) {
            (Some(from), Some(to)) => {
                let count = number(from).zip(number(to)).and_then(|(a, b)| b.checked_sub(a));
                let count = count.map_or_else(|| format!("{to} - {from}"), |n| n.to_string());
                format!(".drop({from}).take({count})")
            }
            (Some(from), None) => format!(".drop({from})"),
            (None, Some(to)) => format!(".take({to})"),
            (None, None) => return None,
        };
        let help = "a part is what is left out and how many are taken: `xs.drop(1).take(2)`";
        // `xs[:-1]` counts from the end, which nothing here does.
        if from.into_iter().chain(to).any(|end| end.starts_with('-')) {
            return Some(Guess::say(help));
        }
        Some(Guess::edit(help, vec![(self.nth(open).span.to(self.nth(close).span), ours)]))
    }

    /// `return a, b;`.
    fn two_values(&self) -> Option<Guess> {
        let first = self.statement_of(self.pos);
        if self.word_at(first) != "return" || self.around(self.pos).is_some_and(|open| !self.is_at(open, LBrace)) {
            return None;
        }
        let end = (self.pos..self.toks.len()).find(|&i| self.is_at(i, Semi) || self.is_at(i, RBrace))?;
        let (lo, hi) = (self.nth(first + 1).span, self.nth(end - 1).span);
        let edits = vec![(Span { hi: lo.lo, ..lo }, "(".to_string()), (Span { lo: hi.hi, ..hi }, ")".to_string())];
        Some(Guess::edit("two values are one pair: `return (a, b);`", edits))
    }

    /// `if c { a } else { b }` where a value stands.
    fn choice_in_braces(&self) -> Option<Vec<Guess>> {
        let ends = |i: &usize| matches!(self.kind_at(*i), TokenKind::Punct(Semi | LBrace | RBrace));
        let asks = (self.trail.start..self.pos).rev().take_while(|i| !ends(i)).find(|&i| self.word_at(i) == "if")?;
        // `if (n > 3 {` lacks its `)`.
        if self.around(self.pos).is_some_and(|bracket| bracket > asks) {
            return None;
        }
        let help = "as a value it is `if c then a else b`";
        let said = Some(vec![Guess::say(help)]);
        let mut edits = Vec::new();
        let mut open = self.pos;
        loop {
            let Some(close) = self.closing(open) else { return said };
            if close == open + 1 || (open..close).any(|i| self.is_at(i, Semi)) {
                return said;
            }
            let is_last = self.word_at(open - 1) == "else";
            edits.push((self.brace(open), if is_last { " " } else { " then " }.to_string()));
            edits.push((Span { lo: self.nth(close - 1).span.hi, ..self.nth(close).span }, String::new()));
            if is_last {
                return Some(Guess::edit(help, edits).or_said());
            }
            let next = (close + 1..self.toks.len()).find(|&i| self.is_at(i, LBrace) || self.is_at(i, Semi));
            match next {
                Some(next) if self.word_at(close + 1) == "else" && self.is_at(next, LBrace) => open = next,
                _ => return said,
            }
        }
    }

    /// `[x * 2 for x in xs if x > 1]`.
    fn comprehension(&self) -> Option<Guess> {
        let open = self.around(self.pos).filter(|&open| self.is_at(open, LBracket))?;
        let close = self.closing(open)?;
        let var = self.word_at(self.pos + 1);
        if var.is_empty() || self.word_at(self.pos + 2) != "in" || self.pos == open + 1 {
            return None;
        }
        let asks = (self.pos + 3..close).find(|&i| self.word_at(i) == "if");
        let end = asks.unwrap_or(close);
        if end <= self.pos + 3 || asks.is_some_and(|asks| asks + 1 == close) {
            return None;
        }
        let each = self.text_between(open + 1, self.pos - 1);
        let kept = asks.map(|asks| format!(".filter({var} => {})", self.text_between(asks + 1, close - 1)));
        let made = if each == var { String::new() } else { format!(".map({var} => {each})") };
        let ours = format!("{}{}{made}", self.before_a_dot(self.pos + 3, end), kept.unwrap_or_default());
        let all = self.nth(open).span.to(self.nth(close).span);
        Some(Guess::edit(
            "each of a list is made by a member: `xs.filter(x => x > 1).map(x => x * 2)`",
            vec![(all, ours)],
        ))
    }

    /// `n as f64`.
    fn cast(&self, prev: usize) -> Option<Vec<Guess>> {
        let help = "a value becomes one of another type by a member, `n.float`, `n.decimal`, or in a text, `\"{n}\"`";
        let member = match self.word_at(self.pos + 1) {
            "Float" | "float" | "f64" | "f32" | "double" | "number" => ".float",
            "Decimal" => ".decimal",
            _ => return Some(vec![Guess::say(help)]),
        };
        let at = Span { lo: self.nth(prev).span.hi, ..self.nth(self.pos + 1).span };
        Some(Guess::edit(help, vec![(at, member.to_string())]).or_said())
    }

    /// `test "adds one" = ..`.
    fn name_in_quotes(&self, prev: usize) -> Option<Guess> {
        if prev != self.kind_word() || !["test", "law"].contains(&self.word_at(prev)) {
            return None;
        }
        let text = self.text_of(self.nth(self.pos)).trim_matches('"').to_lowercase();
        let words = text.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty());
        let name = words.collect::<Vec<_>>().join("_");
        let help = "a test and a law are called by a name: `test two_cups = { .. }`";
        if name.starts_with(|c: char| c.is_ascii_digit()) || name.is_empty() || is_reserved(&name) {
            return Some(Guess::say(help));
        }
        Some(Guess::edit(help, vec![(self.nth(self.pos).span, name)]))
    }
}
