//! Values as other languages write them: `n ** 2`, `xs[1:3]`, `[x * 2 for x in xs]`, `if c { a } else { b }`.

use super::super::Parser;
use super::super::nearest::Guess;
use crate::span::Span;
use crate::token::Punct::{Colon, Comma, Dot, FatArrow, LBrace, LBracket, LParen, RBrace, RBracket, RParen};
use crate::token::Punct::{Eq, EqEq, Question, Semi, Slash, Star};
use crate::token::{TokenKind, is_reserved};

impl Parser<'_> {
    pub(super) fn value_of_another_language(&self, prev: usize) -> Option<Vec<Guess>> {
        let some = |guess: Option<Guess>| guess.map(Guess::or_said);
        match self.kind_at(self.pos) {
            TokenKind::Punct(Star) if self.is_at(prev, Star) && self.joined(prev) => {
                let both = self.nth(prev).span.to(self.nth(self.pos).span);
                some(Some(Guess::edit("a power is `n ^ 2`", vec![(both, "^".into())])))
            }
            TokenKind::Punct(Colon) => some(self.slice(self.pos).or_else(|| self.map_with_colons())),
            // `xs[n:]` begins like an argument that is named.
            TokenKind::Punct(RBracket) if self.is_at(prev, Colon) => some(self.slice(prev)),
            TokenKind::Punct(Comma) if self.word_at(self.pos.saturating_sub(2)) == "for" => {
                some(self.for_of_parts(prev))
            }
            TokenKind::Punct(Comma) => some(self.text_of_an_assert().or_else(|| self.two_values())),
            TokenKind::Punct(Dot) if self.is_at(self.pos + 1, Dot) => some(self.spread()),
            TokenKind::Punct(Slash) if self.is_at(self.pos + 1, Star) && self.joined(self.pos) => {
                Some(vec![Guess::say("a comment starts with `//` and ends with its line")])
            }
            TokenKind::Punct(LBrace) => self.choice_in_braces(),
            TokenKind::Punct(LParen) if self.word_at(prev) == "for" && self.is_at(self.pos + 2, Comma) => {
                some(self.for_of_parts(self.pos))
            }
            // `for Entry(k, v) in m.entries`.
            TokenKind::Punct(LParen) if self.word_at(prev.saturating_sub(1)) == "for" => some(self.for_of_parts(prev)),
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
                "is" => some(self.is_between(prev)),
                "not" if self.word_at(self.pos + 1) == "in" => some(self.not_in(prev)),
                "fail" => some(self.expected_refusal(prev)),
                word if self.kind_at(prev) == TokenKind::Num => some(self.time(prev, word)),
                _ if self.is_at(prev, RParen) => some(self.body_without_braces(prev)),
                _ => None,
            },
            _ => None,
        }
    }

    /// `for (k, v) in m.entries {`, `for Entry(k, v) in m.entries {`, `for k, v in m.entries {`: what stands for the one
    /// name begins at token `first`. The parts of an entry of a map are known, so each gets its name in the body.
    fn for_of_parts(&self, first: usize) -> Option<Guess> {
        let help = "a `for` takes one name, and no pattern: `for e in m.entries { .. }` has `e.key` and `e.value`";
        let said = Some(Guess::say(help));
        let open = if self.is_at(first + 1, LParen) { first + 1 } else { first };
        let (names, over) = match self.closing(open).filter(|_| self.is_at(open, LParen)) {
            Some(close) => (open + 1, close + 1),
            None => (first, first + 3),
        };
        let Some(block) = (over..self.toks.len()).find(|&i| self.is_at(i, LBrace)) else { return said };
        let is_pair = self.is_at(names + 1, Comma) && over == names + 3 + usize::from(names > first);
        // `for Seat(row, no) in hall.entries`, where a record calls its list so, is of no map.
        let is_named = ["", "Entry"].contains(&self.word_at(first));
        let is_field = (0..self.toks.len()).any(|i| self.word_at(i) == "entries" && self.is_at(i + 1, Colon));
        let is_of_entries = (is_named || first == names)
            && !is_field
            && self.word_at(over) == "in"
            && self.word_at(block - 1) == "entries"
            && self.is_at(block - 2, Dot);
        let (Some(end), true, true) = (self.closing(block), is_pair, is_of_entries) else { return said };
        let body = self.text_between(block, end);
        let is_read = |name: &str| body.split(|c: char| !c.is_alphanumeric() && c != '_').any(|word| word == name);
        // A text reads names too, `"{e}"`.
        let is_new = |name: &&str| !is_read(name) && !self.toks.iter().any(|t| self.text_of(*t) == *name);
        let Some(one) = ["e", "entry"].into_iter().find(is_new) else { return said };
        let parts = [(self.word_at(names), "key"), (self.word_at(names + 2), "value")];
        if parts.iter().any(|(name, _)| name.is_empty()) {
            return said;
        }
        let read = parts.into_iter().filter(|(name, _)| *name != "_" && is_read(name));
        let lets: String = read.map(|(name, part)| format!(" let {name} = {one}.{part};")).collect();
        let (head, after) = (self.nth(first).span.to(self.nth(over - 1).span), self.nth(block).span);
        Some(Guess::edit(help, vec![(head, one.to_string()), (Span { lo: after.hi, ..after }, lets)]))
    }

    /// `x is Some(n)`, `n is Int`.
    fn is_between(&self, prev: usize) -> Option<Guess> {
        let help =
            "a value has the type that is written, so nothing asks for it; a variant is asked for by `x.is(Small)`";
        let is_variant = self.word_at(self.pos + 1).starts_with(char::is_uppercase) && self.is_at(self.pos + 2, LParen);
        let Some(close) = self.closing(self.pos + 2).filter(|_| is_variant) else { return Some(Guess::say(help)) };
        let word = Span { lo: self.nth(prev).span.hi, hi: self.nth(self.pos + 1).span.lo, ..self.nth(prev).span };
        // `a + b is Some(n)` would ask `b` alone.
        let first = self.operand_begins(prev);
        if !self.is_whole(first) && self.word_at(first.checked_sub(1)?) != "not" {
            return Some(Guess::say(
                "a variant is asked for by `x.is(Some(n))`, and of what is reckoned by `(a + b).is(Some(n))`",
            ));
        }
        let end = self.nth(close).span;
        let edits = vec![(word, ".is(".to_string()), (Span { lo: end.hi, ..end }, ")".to_string())];
        Some(Guess::edit("a variant is asked for by `x.is(Some(n))`", edits))
    }

    /// `x not in xs`.
    fn not_in(&self, prev: usize) -> Option<Guess> {
        let help = "what is not in it is asked by `not x in xs`";
        let first = self.operand_begins(prev);
        if !self.is_whole(first) {
            return Some(Guess::say(help));
        }
        let (start, not) = (self.nth(first).span, self.nth(self.pos).span);
        let edits = vec![
            (Span { hi: start.lo, ..start }, "not ".to_string()),
            (Span { hi: self.nth(self.pos + 1).span.lo, ..not }, String::new()),
        ];
        Some(Guess::edit(help, edits))
    }

    /// Whether what begins at token `first` is all of an operand, and not the last part of `a + b`.
    fn is_whole(&self, first: usize) -> bool {
        let Some(before) = first.checked_sub(1) else { return false };
        matches!(self.kind_at(before), TokenKind::Punct(LParen | LBracket | LBrace | Comma | FatArrow | Eq | Semi))
            || ["and", "or", "if", "while", "assert", "return", "then", "else", "implies"]
                .contains(&self.word_at(before))
    }

    /// The first token of `a.b(c)[d]`, whose last one is `at`.
    fn operand_begins(&self, at: usize) -> usize {
        let mut first = at;
        loop {
            if self.is_at(first, RParen) || self.is_at(first, RBracket) {
                let Some(open) = (self.trail.start..first).rev().find(|&i| self.closing(i) == Some(first)) else {
                    return first;
                };
                first = open;
                let Some(before) = open.checked_sub(1).filter(|&i| self.joined(i)) else { return first };
                let is_called =
                    !self.word_at(before).is_empty() || self.is_at(before, RParen) || self.is_at(before, RBracket);
                if !is_called {
                    return first;
                }
                first = before;
            } else if first >= 2 && self.is_at(first - 1, Dot) {
                first -= 2;
            } else {
                return first;
            }
        }
    }

    /// `assert a == b, "why";`.
    fn text_of_an_assert(&self) -> Option<Guess> {
        let is_said = self.kind_at(self.pos + 1) == TokenKind::Text && self.is_at(self.pos + 2, Semi);
        let is_assert = self.word_at(self.statement_of(self.pos)) == "assert";
        let said = self.nth(self.pos).span.to(self.nth(self.pos + 1).span);
        let help = "an `assert` carries no text: the name of its test says what holds";
        (is_said && is_assert).then(|| Guess::edit(help, vec![(said, String::new())]))
    }

    /// `assert buy(0) == fail Nothing;`.
    fn expected_refusal(&self, prev: usize) -> Option<Guess> {
        let first = self.statement_of(self.pos);
        if self.word_at(first) != "assert" || !self.is_at(prev, EqEq) {
            return None;
        }
        let assert = Span { hi: self.nth(first + 1).span.lo, ..self.nth(first).span };
        let edits = vec![(assert, String::new()), (self.nth(prev).span, "->".to_string())];
        Some(Guess::edit("a test says what a call answers with an arrow: `buy(0) -> fail Nothing;`", edits))
    }

    /// `5 minutes`.
    fn time(&self, prev: usize, word: &str) -> Option<Guess> {
        let unit = match word.trim_end_matches('s') {
            "m" | "milli" | "millisecond" => "ms",
            "" | "sec" | "second" => "s",
            "min" | "minute" => "min",
            "h" | "hour" => "h",
            "d" | "day" => "d",
            _ => return None,
        };
        let at = self.nth(prev).span.to(self.nth(self.pos).span);
        let ours = format!("{}{unit}", self.text_of(self.nth(prev)));
        Some(Guess::edit("a time is a number with its unit, in one word: `5min`", vec![(at, ours)]))
    }

    /// `if (c) xs.push(1);`.
    fn body_without_braces(&self, prev: usize) -> Option<Guess> {
        let first = self.statement_of(self.pos);
        let is_head = ["if", "while"].contains(&self.word_at(first)) && self.closing(first + 1) == Some(prev);
        let end = (self.pos..self.toks.len()).find(|&i| self.is_at(i, Semi) || self.is_at(i, LBrace))?;
        if !is_head || !self.is_at(end, Semi) {
            return None;
        }
        let (start, semi) = (self.nth(self.pos).span, self.nth(end).span);
        let edits = vec![(Span { hi: start.lo, ..start }, "{ ".into()), (Span { lo: semi.hi, ..semi }, " }".into())];
        Some(Guess::edit("a body stands in braces: `if c { .. }`", edits))
    }

    /// `[...xs, 1]` and `Cup(...c, size: 1)`.
    fn spread(&self) -> Option<Guess> {
        let open = self.around(self.pos).filter(|&open| open + 1 == self.pos)?;
        let close = self.closing(open)?;
        let from = (self.pos..close).find(|&i| !self.is_at(i, Dot))?;
        let comma = (from..close).find(|&i| self.is_at(i, Comma) && self.around(i) == Some(open));
        let end = comma.unwrap_or(close);
        let of = self.before_a_dot(from, end);
        let rest = comma.filter(|&comma| comma + 1 < close).map(|comma| self.text_between(comma + 1, close - 1));
        let is_list = self.is_at(open, LBracket);
        let ours = match rest {
            None => of,
            Some(rest) if is_list => format!("{of} + [{rest}]"),
            Some(rest) => format!("{of}.with({rest})"),
        };
        let first = if is_list { open } else { open.checked_sub(1)? };
        let help = "a longer list is `xs + [1]`, a changed record `c.with(size: 1)`";
        let is_plain = is_list || self.word_at(first).starts_with(char::is_uppercase);
        is_plain.then(|| Guess::edit(help, vec![(self.nth(first).span.to(self.nth(close).span), ours)]))
    }

    /// The bracket that is open at token `at`.
    pub(super) fn around(&self, at: usize) -> Option<usize> {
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

    /// `{ "a": 1 }` and `Map("a": 1)`; `{ size: 1 }` is a record.
    fn map_with_colons(&self) -> Option<Guess> {
        let open = self.around(self.pos)?;
        let close = self.closing(open)?;
        let is_map = self.is_at(open, LParen) && self.word_at(open.checked_sub(1)?) == "Map";
        if !is_map && !self.is_at(open, LBrace) {
            return None;
        }
        if !is_map && !matches!(self.kind_at(open + 1), TokenKind::Text | TokenKind::Num) {
            let is_first = self.pos == open + 2 && !self.word_at(open + 1).is_empty();
            return is_first
                .then(|| Guess::say("a value of a record is its type with its fields: `Cup(size: 1, milk: true)`"));
        }
        let gap = |i: usize| Span { lo: self.nth(i - 1).span.hi, hi: self.nth(i + 1).span.lo, ..self.nth(i).span };
        let colons = (open..close).filter(|&i| self.is_at(i, Colon) && self.around(i) == Some(open));
        let mut edits: Vec<(Span, String)> = colons.map(|i| (gap(i), " -> ".to_string())).collect();
        if !is_map {
            let (first, last) = (self.nth(open).span, self.nth(close).span);
            edits.insert(0, (Span { hi: self.nth(open + 1).span.lo, ..first }, "Map(".to_string()));
            edits.push((Span { lo: self.nth(close - 1).span.hi, ..last }, ")".to_string()));
        }
        Some(Guess::edit("a map is `Map(\"a\" -> 1, \"b\" -> 2)`", edits))
    }

    /// Whether the cursor is in the parentheses of a type: `Cup(size = 1)`.
    pub(in crate::parser) fn is_of_a_type(&self) -> bool {
        let before = self.around(self.pos).and_then(|open| open.checked_sub(1));
        before.is_some_and(|i| self.word_at(i).starts_with(char::is_uppercase))
    }

    /// `c ? a : b`.
    pub(in crate::parser) fn choice_with_a_question(&self) -> Option<Guess> {
        let around = self.around(self.pos);
        let ends = |i: usize| match self.kind_at(i) {
            TokenKind::Punct(Semi | Comma | Eq | FatArrow | LBrace | RBrace) => {
                self.around(i) == around || Some(i) == around
            }
            TokenKind::Word => self.word_at(i) == "return",
            _ => Some(i) == around,
        };
        let first = (self.trail.start..self.pos).rev().find(|&i| ends(i))? + 1;
        // Of `a ? b : c ? d : e` the last one is a choice in the choice, and its own error.
        let mut inner = 0;
        let colon = (self.pos + 1..self.toks.len()).find(|&i| {
            match self.kind_at(i) {
                _ if self.around(i) != around => return false,
                TokenKind::Punct(Question) => inner += 1,
                TokenKind::Punct(Colon) => inner -= 1,
                _ => {}
            }
            inner < 0
        })?;
        let end = (self.pos..self.toks.len()).find(|&i| self.is_at(i, Semi)).unwrap_or(self.toks.len());
        if colon > end || first == self.pos {
            return None;
        }
        let start = self.nth(first).span;
        let edits = vec![
            (Span { hi: start.lo, ..start }, "if ".to_string()),
            (self.nth(self.pos).span, "then".to_string()),
            (self.nth(colon).span, "else".to_string()),
        ];
        Some(Guess::edit("a choice is `if c then a else b`", edits))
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
