//! Forms of TypeScript, Python and Rust that a first program is written with, and what each is here.
//!
//! Every one is known by the tokens around the error. Its edit is checked like any other guess ([`super::nearest`]): one
//! that does not take the error away is not shown.

mod expr;
mod text;

use super::Parser;
use super::nearest::Guess;
use crate::span::Span;
use crate::token::{LexError, Punct, Token, TokenKind};
use Punct::{Arrow, Bar, Colon, Comma, Dot, Eq, EqEq, FatArrow, LBrace, LBracket, LParen, NotEq};
use Punct::{Question, RBrace, RBracket, RParen, Semi, Slash};

/// Words that stand before a declaration elsewhere, and what stands there instead.
const BEFORE_A_KIND: &[(&str, &str, &str)] = &[
    ("export", "pub ", "`pub` lets other modules name it"),
    ("public", "pub ", "`pub` lets other modules name it"),
    ("private", "", "what is not `pub` is private to its module"),
    ("async", "", "nothing says `async`: only a `task` waits, and it says nothing of it"),
];

/// Words that begin a declaration elsewhere and none here.
const NO_KIND: &[(&str, &str)] = &[
    ("impl", "functions stand by themselves, with the value as a parameter: `fn total(cart: Cart) -> Int = ..`"),
    ("namespace", "a file is a module, and its path is the module's name"),
    ("package", "a file is a module, and its path is the module's name"),
    ("module", "a file is a module, and its path is the module's name"),
    ("mod", "a file is a module, and its path is the module's name"),
];

/// Words of statements and expressions: what stands in their place, when one text does, and what is said of it.
const IN_A_BODY: &[(&str, Option<&str>, &str)] = &[
    ("elif", Some("else if"), "it is two words: `else if c { .. }`"),
    ("elsif", Some("else if"), "it is two words: `else if c { .. }`"),
    ("elseif", Some("else if"), "it is two words: `else if c { .. }`"),
    ("switch", Some("match"), "a choice by value is `match x { A => 1; B => 2; }`"),
    ("const", Some("let"), "a name in a body is a `let`, or a `var` when it changes"),
    ("val", Some("let"), "a name in a body is a `let`, or a `var` when it changes"),
    ("final", Some("let"), "a name in a body is a `let`, or a `var` when it changes"),
    ("foreach", Some("for"), "it is `for x in xs { .. }`"),
    ("new", Some(""), "a value is made by the name of its type: `Item(\"tea\", price: 3)`"),
    ("await", Some(""), "nothing says `await`: a call is over when its value is there"),
    ("forall", None, "a law asks it of a list: `t.states.all(w => w.cups >= 0)`"),
    ("delete", None, "an entry goes by `m.remove(key);`"),
    ("del", None, "an entry goes by `m.remove(key);`"),
    ("case", Some(""), "an arm is `pattern => value;`"),
    ("try", None, "a failure passes up by itself; `x else 0` says what holds instead"),
    ("catch", None, "a failure passes up by itself; `x else 0` says what holds instead"),
    ("except", None, "a failure passes up by itself; `x else 0` says what holds instead"),
];

impl Parser<'_> {
    /// What the text at the cursor is here, if it is a form of another language.
    pub(super) fn of_another_language(&self) -> Vec<Guess> {
        if self.pos == self.trail.start
            && let Some((_, ours)) =
                [("let", "const"), ("var", "state")].iter().find(|(w, _)| *w == self.word_at(self.pos))
        {
            let help = "a value of a module is a `const`, and one that changes a `state`: `state cups: Int = 0;`";
            return Guess::edit(help, vec![(self.nth(self.pos).span, ours.to_string())]).or_said();
        }
        let prev = self.pos.saturating_sub(1);
        let some = |guess: Option<Guess>| guess.map(|g| vec![g]);
        let is = |p: Punct| self.nth(self.pos).kind == TokenKind::Punct(p);
        if let Some((_, says)) = NO_KIND.iter().find(|(word, _)| *word == self.word_at(self.trail.start)) {
            return vec![Guess::say(says)];
        }
        if let Some(ours) = self.type_in_braces() {
            return ours.or_said();
        }
        if let Some(ours) = self.text_in_a_text() {
            return ours.or_said();
        }
        if let Some(ours) = self.kind_in_the_name(prev) {
            return ours.or_said();
        }
        let found = match self.nth(self.pos).kind {
            TokenKind::Punct(RBracket) => some(self.list_type(prev)),
            TokenKind::Punct(Arrow) => some(self.function_type()),
            TokenKind::Punct(Eq) => some(self.long_comparison(prev)).or_else(|| some(self.state_without_kind())),
            TokenKind::Punct(LParen) => some(self.for_in_parentheses(prev)).or_else(|| some(self.test_as_a_call())),
            TokenKind::Punct(LBrace) => some(self.record_in_braces(prev)),
            TokenKind::Punct(Bar) => some(self.closure()),
            TokenKind::Punct(Question) if self.is_type(prev) => some(self.option(prev)),
            TokenKind::Punct(Question) if self.is_at(self.pos + 1, Colon) => some(self.optional_field(prev)),
            TokenKind::Punct(Semi) => some(self.semi_between_items()),
            TokenKind::Punct(Question) if self.kind_at(self.pos + 1) == TokenKind::Punct(Question) => {
                let both = self.nth(self.pos).span.to(self.nth(self.pos + 1).span);
                Some(vec![Guess::edit("a value for one that is missing: `x else 0`", vec![(both, "else".into())])])
            }
            TokenKind::Punct(Colon) => self.colon(prev),
            TokenKind::Error(LexError::UnexpectedChar) => self.character(prev),
            _ => None,
        };
        let found = found.or_else(|| self.value_of_another_language(prev)).or_else(|| self.word_of_a_body(prev));
        let found = found.or_else(|| (is(RBrace) && prev > 0).then(|| self.last_value(prev)).flatten());
        found.or_else(|| self.before_a_kind()).unwrap_or_default()
    }

    fn kind_at(&self, i: usize) -> TokenKind {
        self.nth(i.min(self.toks.len().saturating_sub(1))).kind
    }

    fn is_at(&self, i: usize, p: Punct) -> bool {
        self.kind_at(i) == TokenKind::Punct(p)
    }

    fn word_at(&self, i: usize) -> &str {
        if self.kind_at(i) == TokenKind::Word { self.text_of(self.nth(i)) } else { "" }
    }

    fn joined(&self, i: usize) -> bool {
        self.nth(i).span.hi == self.nth(i + 1).span.lo
    }

    /// The token that closes the bracket at `open`.
    fn closing(&self, open: usize) -> Option<usize> {
        let mut depth = 0;
        for i in open..self.toks.len() {
            match self.kind_at(i) {
                TokenKind::Punct(LParen | LBracket | LBrace) => depth += 1,
                TokenKind::Punct(RParen | RBracket | RBrace) => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                return Some(i);
            }
        }
        None
    }

    /// The first token of the statement that token `at` is in.
    fn statement_of(&self, at: usize) -> usize {
        let mut depth = 0;
        for i in (self.trail.start..at).rev() {
            match self.kind_at(i) {
                TokenKind::Punct(RParen | RBracket) => depth += 1,
                TokenKind::Punct(LParen | LBracket) => depth -= 1,
                TokenKind::Punct(Semi | LBrace | RBrace) if depth <= 0 => return i + 1,
                _ => {}
            }
        }
        self.trail.start
    }

    fn text_between(&self, from: usize, to: usize) -> &str {
        self.src.get(self.nth(from).span.lo as usize..self.nth(to).span.hi as usize).unwrap_or("")
    }

    /// Whether token `at` ends a type: `Cup` or `List[Cup]` behind a `:`, a `->` or inside of `[ ]`.
    fn is_type(&self, at: usize) -> bool {
        let first = self.type_begins(at);
        let before = first.checked_sub(1).map(|i| self.kind_at(i));
        self.word_at(first).starts_with(char::is_uppercase)
            && matches!(before, Some(TokenKind::Punct(Colon | Arrow | LBracket)))
    }

    fn type_begins(&self, at: usize) -> usize {
        if !self.is_at(at, RBracket) {
            return at;
        }
        (self.trail.start..at).rev().find(|&i| self.closing(i) == Some(at)).map_or(at, |open| open.saturating_sub(1))
    }

    /// `Cup?`.
    fn option(&self, prev: usize) -> Option<Guess> {
        let first = self.type_begins(prev);
        let at = self.nth(first).span.to(self.nth(self.pos).span);
        let ours = format!("Option[{}]", self.text_between(first, prev));
        Some(Guess::edit("what may not be there is an `Option[T]`", vec![(at, ours)]))
    }

    /// `milk?: Bool`.
    fn optional_field(&self, prev: usize) -> Option<Guess> {
        let open = self.around(self.pos).filter(|&open| self.is_at(open, LParen) && !self.word_at(prev).is_empty())?;
        let first = self.pos + 2;
        let end = (first..self.toks.len()).find(|&i| {
            self.around(i) == Some(open) && matches!(self.kind_at(i), TokenKind::Punct(Comma | RParen | Semi | Eq))
        })?;
        let ty = self.nth(first).span.to(self.nth(end - 1).span);
        let ours = format!("Option[{}]", self.text_between(first, end - 1));
        let edits = vec![(self.nth(self.pos).span, String::new()), (ty, ours)];
        (end > first).then(|| Guess::edit("what may not be there is an `Option[T]`", edits))
    }

    /// `type Cup(size: Int; milk: Bool)`.
    fn semi_between_items(&self) -> Option<Guess> {
        let open = self.around(self.pos).filter(|&open| self.is_at(open, LParen))?;
        let is_item = !self.word_at(self.pos + 1).is_empty() && self.is_at(self.pos + 2, Colon);
        let close = self.closing(open).filter(|_| is_item)?;
        let all = (open..close).filter(|&i| self.is_at(i, Semi) && self.around(i) == Some(open));
        Some(Guess::edit("items are separated by `,`", all.map(|i| (self.nth(i).span, ",".to_string())).collect()))
    }

    /// `Item[]`.
    fn list_type(&self, prev: usize) -> Option<Guess> {
        let of = prev.checked_sub(1)?;
        let before = of.checked_sub(1)?;
        let is_type = matches!(self.kind_at(before), TokenKind::Punct(Colon | Arrow | LBracket | Comma));
        if !self.is_at(prev, LBracket) || self.word_at(of).is_empty() || !self.joined(of) || !is_type {
            return None;
        }
        let list = format!("List[{}]", self.word_at(of));
        let at = self.nth(of).span.to(self.nth(self.pos).span);
        Some(Guess::edit(&format!("a list of them is `{list}`"), vec![(at, list.clone())]))
    }

    /// `let f: Int -> Int = ..`.
    fn function_type(&self) -> Option<Guess> {
        let start = self.statement_of(self.pos);
        let first = start + 3;
        if !["let", "var"].contains(&self.word_at(start)) || !self.is_at(start + 2, Colon) || first >= self.pos {
            return None;
        }
        let end = (self.pos..self.toks.len()).find(|&i| self.is_at(i, Eq) || self.is_at(i, Semi))?;
        let at = self.nth(first).span.to(self.nth(end - 1).span);
        let ours = format!("({})", self.text_between(first, end - 1));
        Some(Guess::edit("the type of a function that is kept stands in parentheses", vec![(at, ours)]))
    }

    /// `===` and `!==`.
    fn long_comparison(&self, prev: usize) -> Option<Guess> {
        let ours = if self.is_at(prev, EqEq) { "==" } else { "!=" };
        if !(self.is_at(prev, EqEq) || self.is_at(prev, NotEq)) || !self.joined(prev) {
            return None;
        }
        let at = self.nth(prev).span.to(self.nth(self.pos).span);
        Some(Guess::edit("`==` and `!=` compare whole values of one type", vec![(at, ours.into())]))
    }

    /// `test_adds_up = { .. }`, `pub rule_pay(id: Int) = ..`: the kind and the name are two words.
    fn kind_in_the_name(&self, prev: usize) -> Option<Guess> {
        const KINDS: [&str; 9] = ["type", "const", "state", "fn", "rule", "task", "flow", "test", "law"];
        let begins = prev == self.trail.start
            || self.word_at(prev.saturating_sub(1)) == "pub"
            || self.is_at(prev.saturating_sub(1), RParen);
        let (kind, name) = self.word_at(prev).split_once('_').filter(|(_, name)| !name.is_empty())?;
        if !begins || self.pos <= self.trail.start || !KINDS.contains(&kind) {
            return None;
        }
        let help = format!("a declaration is its kind, then its name: `{kind} {name}`");
        Some(Guess::edit(&help, vec![(self.nth(prev).span, format!("{kind} {name}"))]))
    }

    /// `secret = 7`, where a declaration belongs.
    fn state_without_kind(&self) -> Option<Guess> {
        let name = self.nth(self.trail.start);
        if self.pos != self.trail.start + 1 || self.word_at(self.trail.start).is_empty() {
            return None;
        }
        let help = "a place that changes is a `state`, a value that does not a `const`: `state cups: Int = 0;`";
        let ty = match (self.kind_at(self.pos + 1), self.word_at(self.pos + 1)) {
            (TokenKind::Num, _) => "Int",
            (TokenKind::Text, _) => "Text",
            (_, "true" | "false" | "True" | "False") => "Bool",
            _ => return Some(Guess::say(help)),
        };
        let start = Span { hi: name.span.lo, ..name.span };
        let end = Span { lo: name.span.hi, ..name.span };
        Some(Guess::edit(help, vec![(start, "state ".into()), (end, format!(": {ty}"))]))
    }

    /// `for (const item of cart) {`, `for (item in cart)`.
    fn for_in_parentheses(&self, prev: usize) -> Option<Guess> {
        if self.word_at(prev) != "for" {
            return None;
        }
        let close = self.closing(self.pos)?;
        if (self.pos..close).any(|i| self.is_at(i, Semi)) {
            return Some(Guess::say("`for i in 0..<n { .. }` counts; `while c { .. }` goes on as long as c holds"));
        }
        let name = self.pos + 1 + usize::from(["const", "let", "var", "auto"].contains(&self.word_at(self.pos + 1)));
        let (var, over) = (self.nth(name).span, name + 1);
        let is_in = ["of", "in"].contains(&self.word_at(over)) || self.is_at(over, Colon);
        if !is_in || self.word_at(name).is_empty() {
            return None;
        }
        let head = Span { hi: self.nth(over).span.hi, ..self.nth(self.pos).span };
        let text = format!("{} in", self.src.get(var.lo as usize..var.hi as usize)?);
        Some(Guess::edit("it is `for x in xs { .. }`", vec![(head, text), (self.nth(close).span, String::new())]))
    }

    /// `test("adds up", () => { .. })`.
    fn test_as_a_call(&self) -> Option<Guess> {
        let names = ["test", "it", "describe"];
        let is_test = self.pos == self.trail.start + 1 && names.contains(&self.word_at(self.trail.start));
        is_test.then(|| Guess::say("a test is a declaration with a name: `test adds_up = { assert total() == 11; }`"))
    }

    /// `Item { name: "tea" }`.
    fn record_in_braces(&self, prev: usize) -> Option<Guess> {
        let is_type = self.word_at(prev).starts_with(char::is_uppercase);
        if !is_type || self.word_at(self.pos + 1).is_empty() || !self.is_at(self.pos + 2, Colon) {
            return None;
        }
        let close = self.closing(self.pos)?;
        let open = Span { lo: self.nth(prev).span.hi, ..self.nth(self.pos + 1).span };
        let open = Span { hi: self.nth(self.pos + 1).span.lo, ..open };
        let end = Span { lo: self.nth(close - 1).span.hi, ..self.nth(close).span };
        let end = if self.is_at(close - 1, Comma) { self.nth(close - 1).span.to(end) } else { end };
        let help = "a value of a record is `Item(\"tea\", price: 3)`, in parentheses";
        Some(Guess::edit(help, vec![(open, "(".into()), (end, ")".into())]))
    }

    /// `|a| a.price`, `|a, b| a + b`.
    fn closure(&self) -> Option<Guess> {
        let end = (self.pos + 1..self.toks.len())
            .find(|&i| !matches!(self.kind_at(i), TokenKind::Word | TokenKind::Punct(Comma)))?;
        if !self.is_at(end, Bar) || self.is_at(self.pos.checked_sub(1)?, Bar) {
            return None;
        }
        let names = self.src.get(self.nth(self.pos).span.hi as usize..self.nth(end).span.lo as usize)?.trim();
        let ours = if end == self.pos + 2 { format!("{names} =>") } else { format!("({names}) =>") };
        let at = self.nth(self.pos).span.to(self.nth(end).span);
        Some(Guess::edit("a small function is `x => x + 1`, or `it + 1` where one is asked for", vec![(at, ours)]))
    }

    fn colon(&self, prev: usize) -> Option<Vec<Guess>> {
        if self.is_at(self.pos + 1, Colon) {
            return self.double_colon().map(|g| vec![g]);
        }
        let statement = self.statement_of(self.pos);
        let first = self.word_at(statement);
        let form = match first {
            "if" => "`if c { .. }`, and as a value `if c then a else b`",
            "elif" | "else" => "`else { .. }`, `else if c { .. }`",
            "for" => "`for x in xs { .. }`",
            "while" => "`while c { .. }`",
            _ => "",
        };
        if !form.is_empty() {
            return Some(vec![Guess::say(&format!("a body stands in braces: {form}"))]);
        }
        let colon = self.nth(self.pos).span;
        let kind = self.trail.start + usize::from(self.word_at(self.trail.start) == "pub");
        let in_head = statement == self.trail.start && self.is_at(prev, RParen);
        if in_head && ["fn", "rule", "task", "function", "def"].contains(&self.word_at(kind)) {
            let arrow = if self.joined(prev) { " ->" } else { "->" };
            return Some(vec![Guess::edit(
                "what it gives stands behind `->`: `fn total() -> Int`",
                vec![(colon, arrow.into())],
            )]);
        }
        let help = "an arm is `pattern => value;`";
        let arrow = if self.joined(prev) { " =>" } else { "=>" };
        self.in_a_match(statement).then(|| Guess::edit(help, vec![(colon, arrow.into())]).or_said())
    }

    /// Whether the block that token `at` is directly in is one of a `match`.
    fn in_a_match(&self, at: usize) -> bool {
        let mut depth = 0;
        for i in (self.trail.start..at).rev() {
            match self.kind_at(i) {
                TokenKind::Punct(RBrace) => depth += 1,
                TokenKind::Punct(LBrace) if depth > 0 => depth -= 1,
                TokenKind::Punct(LBrace) => {
                    let head =
                        (self.trail.start..i).rev().take_while(|&i| !self.is_at(i, Semi) && !self.is_at(i, LBrace));
                    return head.into_iter().any(|i| ["match", "switch"].contains(&self.word_at(i)));
                }
                _ => {}
            }
        }
        false
    }

    /// `std::collections::HashMap`, `BankError::NoAccount`.
    fn double_colon(&self) -> Option<Guess> {
        if self.word_at(self.trail.start) == "use" {
            let end = (self.pos..self.toks.len()).find(|&i| self.is_at(i, Semi))?;
            let twos = (self.pos..end).filter(|&i| self.is_at(i, Colon) && self.is_at(i + 1, Colon) && self.joined(i));
            let edits = twos.map(|i| (self.nth(i).span.to(self.nth(i + 1).span), ".".into())).collect();
            let help = "a module is named with dots, `use shop.stock;`; `List`, `Map` and `Set` need no `use`";
            return Some(Guess::edit(help, edits));
        }
        let owner = self.pos.checked_sub(1)?;
        let both = self.nth(self.pos).span.to(self.nth(self.pos + 1).span);
        if self.word_at(owner).starts_with(char::is_uppercase) {
            let what = self.word_at(self.pos + 2);
            let help = format!("a variant is named alone, `{what}`");
            return Some(Guess::edit(&help, vec![(self.nth(owner).span.to(both), String::new())]));
        }
        Some(Guess::edit("a module's name is followed by a dot: `stock.take(1)`", vec![(both, ".".into())]))
    }

    /// `#[derive(..)]`, `assert!(..)`, a text in back quotes.
    fn character(&self, prev: usize) -> Option<Vec<Guess>> {
        let found = self.nth(self.pos).span;
        let rest = self.src.get(found.lo as usize..)?;
        if rest.starts_with("#[") {
            let close = self.closing(self.pos + 1)?;
            let next =
                if self.has_comment(close, close + 1) { self.nth(close).span.hi } else { self.nth(close + 1).span.lo };
            let all = Span { hi: next, ..found };
            if self.word_at(self.pos + 2) == "test" {
                return Some(vec![Guess::say("a test is a declaration: `test adds_up = { assert total() == 11; }`")]);
            }
            let help = "a type says nothing of this: its values compare, order and print as they are";
            return Some(vec![Guess::edit(help, vec![(all, String::new())]), Guess::say(help)]);
        }
        if rest.starts_with('`') {
            let text = rest.get(1..)?.split('`').next().filter(|t| !t.contains('\n'))?;
            let all = Span { hi: found.lo + u32::try_from(text.len()).ok()? + 2, ..found };
            let ours = format!("\"{}\"", text.replace("${", "{"));
            return Some(vec![Guess::edit("a text stands in double quotes, with values as `{x}`", vec![(all, ours)])]);
        }
        if rest.starts_with('!') && self.is_at(self.pos + 1, LParen) && prev + 1 == self.pos && self.joined(prev) {
            return self.macro_call(prev).map(|g| vec![g]);
        }
        None
    }

    /// `assert!(a)`, `assert_eq!(a, b)`; there is no other.
    fn macro_call(&self, name: usize) -> Option<Guess> {
        let (open, compares) = (
            self.pos + 1,
            match self.word_at(name) {
                "assert" => None,
                "assert_eq" => Some(" =="),
                "assert_ne" => Some(" !="),
                "" => return None,
                "println" | "print" | "eprintln" => {
                    return Some(Guess::say(
                        "a rule tells its user with `out.line(text);`, in a module that says `use cli;`",
                    ));
                }
                _ => return Some(Guess::say("there are no macros: what is called is a `fn` or a `rule`")),
            },
        );
        let close = self.closing(open)?;
        let head = Span { hi: self.nth(open).span.hi, ..self.nth(name).span };
        let mut edits = vec![(head, "assert ".to_string())];
        if let Some(compares) = compares {
            let mut depth = 0;
            let comma = (open..close).find(|&i| {
                match self.kind_at(i) {
                    TokenKind::Punct(LParen | LBracket | LBrace) => depth += 1,
                    TokenKind::Punct(RParen | RBracket | RBrace) => depth -= 1,
                    _ => {}
                }
                depth == 1 && self.is_at(i, Comma)
            })?;
            edits.push((self.nth(comma).span, compares.into()));
        }
        edits.push((self.nth(close).span, String::new()));
        Some(Guess::edit("`assert` is a statement: `assert a == b;`", edits))
    }

    /// `struct Cup { size: u8 }` and `interface Cup { size: number; }` are a record, `enum Size { Small, Large }` a choice.
    pub(super) fn type_in_braces(&self) -> Option<Guess> {
        let kind = self.kind_word();
        let is_choice = self.word_at(kind) == "enum";
        // `type Cup = { size: number };`
        let open = kind + 2 + usize::from(self.word_at(kind) == "type" && self.is_at(kind + 2, Eq));
        let is_record = ["struct", "interface", "class", "record", "type"].contains(&self.word_at(kind));
        if !(is_choice || is_record) || !self.is_at(open, LBrace) {
            return None;
        }
        let close = self.closing(open).filter(|&close| self.pos > kind && close > open + 1)?;
        let mut edits = Vec::new();
        if self.word_at(self.trail.start) == "export" {
            edits.push((self.nth(self.trail.start).span, "pub".to_string()));
        }
        let brace = Span { lo: self.nth(kind + 1).span.hi, ..self.brace(open) };
        let ends_line = self.nth(open + 1).span.lo > brace.hi;
        edits.push((self.nth(kind).span, "type".to_string()));
        edits.push((
            brace,
            if !is_choice {
                "("
            } else if ends_line {
                " ="
            } else {
                " = "
            }
            .to_string(),
        ));
        // A separator behind the last one goes with the brace.
        let last = close - usize::from(self.is_at(close - 1, Comma) || self.is_at(close - 1, Semi));
        let mut depth = 0;
        for i in open + 1..last {
            let span = self.nth(i).span;
            match self.kind_at(i) {
                TokenKind::Punct(LParen | LBracket | LBrace) => depth += 1,
                TokenKind::Punct(RParen | RBracket | RBrace) => depth -= 1,
                _ => {}
            }
            match self.kind_at(i) {
                TokenKind::Punct(LBrace) if is_choice => edits.push((self.brace(i), "(".to_string())),
                TokenKind::Punct(RBrace) if is_choice => {
                    edits.push((Span { lo: self.nth(i - 1).span.hi, ..span }, ")".to_string()));
                }
                TokenKind::Punct(Comma) if is_choice && depth == 0 => edits.push((span, " |".to_string())),
                TokenKind::Punct(Semi) if !is_choice && depth == 0 => edits.push((span, ",".to_string())),
                // A field is seen by whoever sees its record.
                TokenKind::Word if ["pub", "readonly"].contains(&self.word_at(i)) => {
                    edits.push((Span { hi: self.nth(i + 1).span.lo, ..span }, String::new()));
                }
                _ => {}
            }
        }
        let mut end = self.nth(close).span;
        if !self.has_comment(last - 1, close) {
            end.lo = self.nth(last - 1).span.hi;
        } else if last < close {
            edits.push((self.nth(last).span, String::new()));
        }
        let semi = if self.is_at(close + 1, Semi) { "" } else { ";" };
        edits.push((end, format!("{}{semi}", if is_choice { "" } else { ")" })));
        if self.word_at(kind) == "type" {
            edits.retain(|(span, _)| *span != self.nth(kind).span);
            let help = "the fields of a record stand in parentheses: `type Cup(size: Int, milk: Bool);`";
            return Some(Guess::edit(help, edits));
        }
        let form = if is_choice { "`type Size = Small | Large;`" } else { "`type Order(cups: Int);`" };
        Some(Guess::edit(&format!("there is no `{}` here: write {form}", self.word_at(kind)), edits))
    }

    /// Whether a comment stands between the tokens `from` and `to`.
    fn has_comment(&self, from: usize, to: usize) -> bool {
        let gap = |i: usize| self.src.get(self.nth(i).span.hi as usize..self.nth(i + 1).span.lo as usize);
        (from..to).any(|i| gap(i).is_some_and(|gap| gap.contains("//")))
    }

    /// The `{` at `open` with the space around it. Where a line ends behind it, that stays.
    fn brace(&self, open: usize) -> Span {
        let (brace, next) = (self.nth(open).span, self.nth(open + 1).span);
        let ends_line = self.src.get(brace.hi as usize..next.lo as usize).is_some_and(|gap| gap.contains('\n'));
        Span { lo: self.nth(open - 1).span.hi, hi: if ends_line { brace.hi } else { next.lo }, ..brace }
    }

    /// `elif`, `const x`, `new Item(..)`: the word before the error.
    fn word_of_a_body(&self, prev: usize) -> Option<Vec<Guess>> {
        if self.word_at(self.pos) == "return" && self.is_at(prev, FatArrow) {
            return self.return_in_an_arm(self.pos).map(Guess::or_said);
        }
        // The first word of a declaration is a kind.
        if prev <= self.kind_word() || self.word_at(prev).is_empty() {
            return None;
        }
        if self.word_at(self.pos) == "of" && self.word_at(prev.saturating_sub(1)) == "for" {
            return Some(vec![Guess::edit("it is `for x in xs { .. }`", vec![(self.nth(self.pos).span, "in".into())])]);
        }
        if self.word_at(prev) == "lambda" {
            let colon = (self.pos..self.toks.len()).find(|&i| self.is_at(i, Colon)).filter(|&i| i > self.pos)?;
            let names = self.text_between(self.pos, colon - 1);
            let ours = if colon == self.pos + 1 { format!("{names} =>") } else { format!("({names}) =>") };
            let at = self.nth(prev).span.to(self.nth(colon).span);
            return Some(vec![Guess::edit("a small function is `x => x + 1`", vec![(at, ours)])]);
        }
        let (_, ours, says) = IN_A_BODY.iter().find(|(theirs, ..)| *theirs == self.word_at(prev))?;
        let word = self.nth(prev).span;
        Some(match ours {
            None => vec![Guess::say(says)],
            // With the space behind it.
            Some("") => {
                let and_space = Span { hi: self.nth(self.pos).span.lo, ..word };
                Guess::edit(says, vec![(and_space, String::new())]).or_said()
            }
            Some(ours) => Guess::edit(says, vec![(word, ours.to_string())]).or_said(),
        })
    }

    /// `A => return 1;`: a statement, so it stands in a block.
    fn return_in_an_arm(&self, word: usize) -> Option<Guess> {
        let mut depth = 0;
        let end = (word..self.toks.len()).find(|&i| {
            match self.kind_at(i) {
                TokenKind::Punct(LParen | LBracket | LBrace) => depth += 1,
                TokenKind::Punct(RParen | RBracket | RBrace) => depth -= 1,
                _ => {}
            }
            depth == 0 && self.is_at(i, Semi)
        })?;
        let (start, semi) = (self.nth(word).span, self.nth(end).span);
        let edits = vec![(Span { hi: start.lo, ..start }, "{ ".into()), (Span { lo: semi.hi, ..semi }, " }".into())];
        Some(Guess::edit("a statement in an arm stands in a block: `A => { return 1; }`", edits))
    }

    /// The last value of a body, as Rust writes it: `total }`.
    fn last_value(&self, prev: usize) -> Option<Vec<Guess>> {
        let first = self.statement_of(self.pos);
        let words = ["return", "let", "var", "assert", "fail", "if", "else", "for", "while", "match"];
        let assigns = (first..self.pos).any(|i| self.is_at(i, Eq) || self.is_at(i, FatArrow));
        let gives = (self.trail.start..self.pos).take_while(|&i| !self.is_at(i, Eq)).any(|i| self.is_at(i, Arrow));
        if first >= self.pos || self.is_at(prev, Semi) || words.contains(&self.word_at(first)) || assigns || !gives {
            return None;
        }
        let (start, end) = (self.nth(first).span, self.nth(prev).span);
        let edits = vec![(Span { hi: start.lo, ..start }, "return ".into()), (Span { lo: end.hi, ..end }, ";".into())];
        Some(vec![Guess::edit("a body gives its value with `return`: `return total;`", edits)])
    }

    /// `export function`: the first words of the declaration.
    fn before_a_kind(&self) -> Option<Vec<Guess>> {
        let start = self.trail.start;
        let (_, ours, says) = BEFORE_A_KIND.iter().find(|(word, ..)| *word == self.word_at(start))?;
        let word = self.nth(start).span;
        let mut edits = vec![(Span { hi: self.nth(start + 1).span.lo, ..word }, ours.to_string())];
        if let Some((kind, _)) = crate::kinds::kind_meant(self.word_at(start + 1)) {
            edits.push((self.nth(start + 1).span, kind.to_string()));
        }
        Some(Guess::edit(says, edits).or_said())
    }

    /// `x += 1`, `x++`: the assignment that says the same.
    pub(super) fn increment(&self, op: usize) -> Guess {
        let help = "there is no `+=` or `++`: write `x = x + 1;`";
        let first = self.statement_of(op);
        let is_place = |i: usize| {
            matches!(self.kind_at(i), TokenKind::Word | TokenKind::Num | TokenKind::Text)
                || [Dot, LBracket, RBracket].iter().any(|p| self.is_at(i, *p))
        };
        if first >= op || !(first..op).all(is_place) {
            return Guess::say(help);
        }
        let place = self.text_between(first, op - 1);
        let sign = self.text_of(self.nth(op));
        let both = self.nth(op).span.to(self.nth(op + 1).span);
        if self.kind_at(op + 1) == self.kind_at(op) {
            let start = Span { lo: self.nth(op - 1).span.hi, ..both };
            return Guess::edit(help, vec![(start, format!(" = {place} {sign} 1"))]);
        }
        let Some(end) = (op + 2..self.toks.len()).find(|&i| self.is_at(i, Semi)) else { return Guess::say(help) };
        let mut edits = vec![(both, format!("= {place} {sign}"))];
        // `x -= a - b` takes all of `a - b` away.
        let is_one = |i: usize| {
            !matches!(self.kind_at(i), TokenKind::Punct(p) if ![Dot, LParen, RParen, LBracket, RBracket, Comma].contains(&p))
                && !["mod", "if", "else"].contains(&self.word_at(i))
        };
        if !(op + 2..end).all(is_one) {
            let (from, to) = (self.nth(op + 2).span, self.nth(end - 1).span);
            edits.push((Span { hi: from.lo, ..from }, "(".into()));
            edits.push((Span { lo: to.hi, ..to }, ")".into()));
        }
        Guess::edit(help, edits)
    }
}

/// Whether `t` is a sign that `x += 1` and `x++` are written with.
pub(super) fn is_arithmetic(t: Token) -> bool {
    matches!(t.kind, TokenKind::Punct(Punct::Plus | Punct::Minus | Punct::Star | Slash))
}
