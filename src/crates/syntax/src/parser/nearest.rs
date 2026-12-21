//! The nearest legal form of a text that does not parse.
//!
//! Most errors are a form another language has. Each rule here knows one
//! by the words around the error, and says what spec-lang writes instead.
//! An edit is offered only after the parser has read the declaration with
//! it and the error was gone: a guess that is not legal is never shown.

use super::{Parser, read};
use crate::diag::Diagnostic;
use crate::lexer::margin;
use crate::span::{Span, to_u32};
use crate::token::{Punct, Token, TokenKind};

/// Texts with more errors than this are not in this language; the rest get no help.
const HELPED: usize = 32;

/// One legal form that may be meant.
struct Guess {
    help: String,
    /// Empty when the form is known, but not what to put in it.
    edits: Vec<(Span, String)>,
}

impl Guess {
    fn say(help: &str) -> Self {
        Guess { help: help.to_string(), edits: Vec::new() }
    }

    fn edit(help: &str, edits: Vec<(Span, String)>) -> Self {
        Guess { help: help.to_string(), edits }
    }
}

impl Parser<'_> {
    /// Keep an error met at the cursor.
    pub(super) fn report(&mut self, e: Diagnostic) {
        if e.help.is_none() && self.suggest && self.errors.len() < HELPED && !self.trail.is_abandoned() {
            self.trail.to_help.push((self.errors.len(), self.pos));
        }
        self.errors.push(e);
    }

    /// Give the errors of the declaration just read their nearest legal form,
    /// where there is one. Not done where they are met: that may be deep in
    /// the text, and looking for one reads the declaration again from its start.
    pub(super) fn help(&mut self) {
        let here = self.pos;
        for (nth, met_at) in std::mem::take(&mut self.trail.to_help) {
            self.pos = met_at;
            let guess = self.guesses().into_iter().find(|g| g.edits.is_empty() || self.is_legal(&g.edits, nth));
            if let (Some(g), Some(e)) = (guess, self.errors.get_mut(nth)) {
                e.help = Some(g.help);
                e.edits = g.edits;
            }
        }
        self.pos = here;
    }

    /// A child declaration failed: if the `{` around it is a body that lacks
    /// its `=`, that is the error, and what follows in the body is none.
    pub(super) fn or_body_without_equals(&mut self, e: Diagnostic) -> Diagnostic {
        // The declarations further out see the same error; only the innermost `{` can be the body.
        let looked = self.trail.no_body.replace(self.pos) == Some(self.pos);
        if looked || !self.suggest || self.errors.len() >= HELPED || self.trail.is_abandoned() {
            return e;
        }
        let Some(&open) = self.trail.children.last() else { return e };
        let brace = self.nth(open).span;
        let edit = vec![(Span { hi: brace.lo, ..brace }, "= ".to_string())];
        if !self.is_legal(&edit, self.errors.len()) {
            return e;
        }
        self.trail.abandon();
        let help = "a body follows `=`: `fn f() -> Int = { return 1; }`";
        let mut out = Diagnostic::parse(brace, "expected `=`, found `{`").with_help(help);
        out.edits = edit;
        out
    }

    /// Whether `edits` take away the error at the cursor, the `nth` of the text:
    /// the parser reads the declaration with them, and what stops it there
    /// next, if anything, comes later.
    fn is_legal(&self, edits: &[(Span, String)], nth: usize) -> bool {
        let (from, end) = (self.trail.start, self.declaration_after(self.pos + 1, self.trail.start));
        let lo = self.nth(from).span.lo as usize;
        // From the start of the line, so that the declaration keeps its margin.
        let lo = lo - margin(self.src, lo).unwrap_or(0).min(lo);
        let hi = self.nth(end).span.lo as usize;
        let mut text = String::new();
        let mut at = lo;
        for (span, with) in edits {
            text.push_str(self.src.get(at..span.lo as usize).unwrap_or(""));
            text.push_str(with);
            at = span.hi as usize;
        }
        text.push_str(self.src.get(at..hi).unwrap_or(""));

        let earlier = self.errors.iter().take(nth).filter(|e| e.span.lo as usize >= lo).count();
        let next = read(self.file, &text, false).errors.into_iter().nth(earlier);
        // Counted from the end, because the edits move what follows them.
        let rest = hi.saturating_sub(self.tok().span.hi as usize);
        next.is_none_or(|e| text.len().saturating_sub(e.span.lo as usize) < rest)
    }

    fn guesses(&self) -> Vec<Guess> {
        let found = self.tok();
        let before = |n: usize| self.pos.checked_sub(n).map(|i| self.nth(i));
        let Some(prev) = before(1) else { return self.foreign_character(found) };
        let is = |t: Token, p: Punct| t.kind == TokenKind::Punct(p);
        let joined = prev.span.hi == found.span.lo;
        let increment = vec![Guess::say("there is no `+=` or `++`: write `x = x + 1;`")];
        match found.kind {
            TokenKind::Error(_) => return self.foreign_character(found),
            TokenKind::Punct(Punct::Eq) if is(prev, Punct::Colon) && joined => {
                return vec![Guess::edit(
                    "`=` alone gives a name its value: `let x = 1;`",
                    vec![(prev.span.to(found.span), "=".to_string())],
                )];
            }
            TokenKind::Punct(Punct::Eq) if is_arithmetic(prev) && joined => return increment,
            TokenKind::Punct(Punct::Semi) if is_arithmetic(prev) && before(2).is_some_and(|t| t.kind == prev.kind) => {
                return increment;
            }
            TokenKind::Punct(Punct::Eq) if before(2).is_some_and(|t| is(t, Punct::LParen) || is(t, Punct::Comma)) => {
                return vec![Guess::say("an argument is named with `:`, and `==` compares")];
            }
            TokenKind::Punct(Punct::Eq) => {
                return vec![
                    Guess::edit("`==` compares, `=` assigns", vec![(found.span, "==".to_string())]),
                    arm(found),
                ];
            }
            TokenKind::Punct(Punct::Bar) if is(prev, Punct::Bar) && joined => {
                return vec![Guess::edit(
                    "logic is in words: `a or b`",
                    vec![self.word(prev.span.to(found.span), "or")],
                )];
            }
            TokenKind::Punct(Punct::Question) => {
                return vec![Guess::say("a choice is `if c then a else b`; `?name` alone is a hole")];
            }
            TokenKind::Punct(Punct::Dot) if is(prev, Punct::Dot) => {
                return vec![Guess::say("a range says whether its end is in it: `1..=9` has the 9, `1..<9` has not")];
            }
            TokenKind::Punct(Punct::At) if self.text_of(prev) == "pub" => {
                return vec![Guess::say("notes stand before `pub`: `@why(\"...\") pub rule`")];
            }
            TokenKind::Punct(Punct::Arrow) => return vec![arm(found)],
            _ => {}
        }
        let mut out = Vec::new();
        if let Some(edits) = self.angle_brackets() {
            out.push(Guess::edit("type arguments stand in `[ ]`: `List[Int]`", edits));
        }
        if self.text_of(prev) == "mut" && before(2).is_some_and(|t| self.text_of(t) == "let") {
            let both = before(2).map_or(prev.span, |t| t.span.to(prev.span));
            out.push(Guess::edit("a local that changes is a `var`", vec![(both, "var".to_string())]));
        }
        let after = Span { lo: prev.span.hi, ..prev.span };
        if is(found, Punct::Comma) {
            out.push(Guess::edit("a statement and an arm end in `;`", vec![(found.span, ";".to_string())]));
        } else if self.is_first_on_line(found) || is(found, Punct::RBrace) || found.kind == TokenKind::Eof {
            let line = self.src.get(..prev.span.hi as usize).and_then(|s| s.rsplit('\n').next()).unwrap_or("");
            out.push(Guess::edit(&format!("put `;` after `{}`", line.trim()), vec![(after, ";".to_string())]));
        }
        out.push(Guess::edit("items are separated by `,`", vec![(after, ",".to_string())]));
        out
    }

    /// Characters other languages use and this one has no token for.
    fn foreign_character(&self, found: Token) -> Vec<Guess> {
        let rest = self.src.get(found.span.lo as usize..).unwrap_or("");
        let span = |len: usize| Span { hi: found.span.lo + to_u32(len), ..found.span };
        let edit = |help, span, with| vec![Guess::edit(help, vec![self.word(span, with)])];
        if rest.starts_with("&&") {
            return edit("logic is in words: `a and b`", span(2), "and");
        }
        match rest.chars().next() {
            Some('!') => edit("logic is in words: `not a`", span(1), "not"),
            Some('%') => edit("`%` is only percent; the remainder is `a mod b`", span(1), "mod"),
            Some('#') => vec![Guess::edit("a comment starts with `//`", vec![(span(1), "//".to_string())])],
            Some('\'') => {
                let help = "a text stands in double quotes";
                let line = rest.lines().next().unwrap_or("");
                match line.get(1..).and_then(|l| l.find('\'')).map(|i| i + 1) {
                    Some(end) => {
                        let text = line.get(1..end).unwrap_or("");
                        vec![Guess::edit(help, vec![(span(end + 1), format!("\"{text}\""))])]
                    }
                    None => vec![Guess::say(help)],
                }
            }
            _ => Vec::new(),
        }
    }

    /// `word` in place of `span`, apart from what stands around it.
    fn word(&self, span: Span, word: &str) -> (Span, String) {
        let touches = |c: Option<char>| c.is_some_and(|c| !c.is_whitespace());
        let left = self.src.get(..span.lo as usize).and_then(|s| s.chars().next_back());
        let right = self.src.get(span.hi as usize..).and_then(|s| s.chars().next());
        let pad = |on: bool| if on { " " } else { "" };
        (span, format!("{}{word}{}", pad(touches(left)), pad(touches(right))))
    }

    /// `List<Int>` before the cursor: the edits that make it `List[Int]`.
    fn angle_brackets(&self) -> Option<Vec<(Span, String)>> {
        let kind = |i: usize| self.nth(i).kind;
        let is_type = |i: usize| self.text_of(self.nth(i)).starts_with(char::is_uppercase);
        let start = (self.trail.start + 1..self.pos).rev().take_while(|&i| !ends_type(kind(i))).last()?;
        let first = (start..self.pos).find(|&i| kind(i) == TokenKind::Punct(Punct::Lt) && is_type(i - 1))?;
        let mut open = 0;
        let mut edits = Vec::new();
        for i in first..self.toks.len() {
            let t = self.nth(i);
            match t.kind {
                TokenKind::Punct(Punct::Lt) => {
                    open += 1;
                    edits.push((t.span, "[".to_string()));
                }
                TokenKind::Punct(Punct::Gt) => {
                    open -= 1;
                    edits.push((t.span, "]".to_string()));
                }
                k if ends_type(k) => return None,
                _ => {}
            }
            if open == 0 {
                return Some(edits);
            }
        }
        None
    }

    fn is_first_on_line(&self, t: Token) -> bool {
        margin(self.src, t.span.lo as usize).is_some()
    }
}

/// `=>` in place of `found`.
fn arm(found: Token) -> Guess {
    let help = "an arm is `pattern => value;`, a lambda `x => value`";
    Guess::edit(help, vec![(found.span, "=>".to_string())])
}

fn is_arithmetic(t: Token) -> bool {
    matches!(t.kind, TokenKind::Punct(Punct::Plus | Punct::Minus | Punct::Star | Punct::Slash))
}

/// Tokens no type argument list contains.
fn ends_type(k: TokenKind) -> bool {
    use Punct::{Eq, LBrace, LParen, RBrace, RParen, Semi};
    matches!(k, TokenKind::Punct(Eq | LBrace | LParen | RBrace | RParen | Semi) | TokenKind::Eof)
}
