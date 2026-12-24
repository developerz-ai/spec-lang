//! Where to go on after an error, so that one run reports every error of a text.
//!
//! The place of a word on its line says what it starts: the parser goes on
//! at the next line as far to the left as the item that failed, or at the `}`
//! that closes the block around it. A line further left that is no `}` belongs
//! to an item further out, which goes on in its turn; a declaration goes on
//! at the next line that can start one. Layout only chooses where reading
//! goes on after an error; it never makes one, and never takes one back.

use super::{PResult, Parser};
use crate::diag::Diagnostic;
use crate::lexer::margin;
use crate::token::{Punct, Token, TokenKind, is_reserved};

/// What the parser remembers of the declaration it reads, for its errors.
#[derive(Default)]
pub(super) struct Trail {
    /// The first token of the declaration.
    pub(super) start: usize,
    /// The first token of the one before it, which may have ended too early.
    pub(super) before: usize,
    /// Errors that may have a nearest legal form: which of [`Parser::errors`], and the token it was met at.
    pub(super) to_help: Vec<(usize, usize)>,
    /// The `{` of each declaration around the cursor that holds declarations.
    pub(super) children: Vec<usize>,
    /// Where an error was looked at for a body that lacks its `=`.
    pub(super) no_body: Option<usize>,
    /// The `{` whose `}` stands further left than its line: likely closed by another block's.
    skewed: Option<usize>,
    /// Where a declaration starts inside a block that no `}` closed.
    inside: Option<usize>,
    /// The error is about the whole declaration: what follows in it says nothing.
    abandoned: bool,
}

impl Trail {
    /// The error being made says all there is to say about this declaration.
    pub(super) fn abandon(&mut self) {
        self.abandoned = true;
    }

    pub(super) fn is_abandoned(&self) -> bool {
        self.abandoned
    }
}

impl Parser<'_> {
    /// A `use` or a declaration of the file; `None` when it goes on after an error in one.
    pub(super) fn top_level<T>(&mut self, read: fn(&mut Self) -> PResult<T>) -> Option<T> {
        let from = self.pos;
        self.trail = Trail { start: from, before: self.trail.start, ..Trail::default() };
        let out = read(self);
        let out = out.map_err(|e| self.next_declaration(e, from)).ok();
        self.help();
        out
    }

    /// `item* "}"`, after the `{` that is token `open`.
    pub(super) fn items<T>(&mut self, open: usize, what: &str, item: fn(&mut Self) -> PResult<T>) -> PResult<Vec<T>> {
        let mut out = Vec::new();
        while !self.is_punct(Punct::RBrace) {
            if self.at_eof() {
                let e = self.expected(what);
                return Err(e.with_help(self.unclosed(open)));
            }
            let from = self.pos;
            match item(self) {
                Ok(x) => out.push(x),
                Err(e) => self.next_item(e, from, open)?,
            }
        }
        if self.margin_of(self.pos).is_some_and(|m| m < self.line_margin(open)) {
            self.trail.skewed.get_or_insert(open);
        }
        self.bump();
        Ok(out)
    }

    /// Report `e`, met in the item that starts at token `from`, and move to
    /// the next item of the block `open`; or give `e` back when it is not
    /// this block that goes on.
    fn next_item(&mut self, e: Diagnostic, from: usize, open: usize) -> PResult<()> {
        // Of `interface Cup { .. }` its first word is wrong, not each field.
        let is_theirs = !self.trail.children.is_empty() && self.begins_like_another_language();
        if self.trail.abandoned || is_theirs {
            return Err(e);
        }
        let Some(margin) = self.margin_of(from) else { return Err(e) };
        if margin <= self.line_margin(open) && self.starts_declaration(from) {
            self.trail.inside = Some(from);
            let lo = self.nth(from).span;
            let name = self.src.get(lo.lo as usize..self.tok().span.hi as usize).unwrap_or("");
            let found = format!("expected `}}`, found the declaration `{name}`");
            return Err(Diagnostic::parse(lo.to(self.tok().span), found).with_help(self.unclosed(open)));
        }
        let Some(at) = self.next_at(from, margin) else { return Err(e) };
        self.report(e);
        self.pos = at;
        Ok(())
    }

    /// The next token after `from`, not before the error, that starts a line
    /// at `margin`, or closes the block around the item that starts there.
    fn next_at(&self, from: usize, margin: usize) -> Option<usize> {
        for at in self.pos.max(from + 1)..self.toks.len() {
            let Some(here) = self.margin_of(at) else { continue };
            let t = self.nth(at);
            let closes = t.kind == TokenKind::Punct(Punct::RBrace);
            if t.kind == TokenKind::Eof || (here < margin && !closes) {
                return None;
            }
            // A `}` as far left as the item closes the item.
            if here < margin || (here == margin && !closes) {
                return Some(at);
            }
        }
        None
    }

    /// Report `e`, met in the declaration that starts at token `from`, and
    /// move to the next declaration, or to the end.
    fn next_declaration(&mut self, e: Diagnostic, from: usize) {
        self.report(e);
        let at = self.trail.inside.unwrap_or(self.pos).max(from + 1);
        self.pos = self.declaration_after(at, from);
    }

    /// The first token from `at` on that starts a declaration as far left as the one at `from`.
    pub(super) fn declaration_after(&self, at: usize, from: usize) -> usize {
        let margin = self.margin_of(from).unwrap_or(0);
        let end = self.toks.len().saturating_sub(1);
        (at..end).find(|&i| self.margin_of(i) == Some(margin) && self.starts_declaration(i)).unwrap_or(end)
    }

    /// `@`, or two words of which the first can begin a declaration: no statement begins like that.
    fn starts_declaration(&self, at: usize) -> bool {
        let (t, next) = (self.nth(at), self.nth(at + 1));
        let note = |t: Token| t.kind == TokenKind::Punct(Punct::At);
        let named = next.kind == TokenKind::Word || note(next);
        let begins = |word: &str| !is_reserved(word) || matches!(word, "pub" | "use");
        note(t) || t.kind == TokenKind::Word && named && begins(self.text_of(t))
    }

    /// `` no `}` closes `rule up() = {` ``: of the open blocks, the one whose `}` another block seems to have taken.
    fn unclosed(&self, open: usize) -> String {
        let brace = self.nth(self.trail.skewed.unwrap_or(open)).span;
        let line = self.src.get(..brace.hi as usize).and_then(|s| s.rsplit('\n').next()).unwrap_or("{");
        format!("no `}}` closes `{}`", line.trim())
    }

    /// Token `at`, counted from the start of the text.
    pub(super) fn nth(&self, at: usize) -> Token {
        self.toks.get(at).or(self.toks.last()).copied().unwrap_or(self.tok())
    }

    pub(super) fn margin_of(&self, at: usize) -> Option<usize> {
        margin(self.src, self.nth(at).span.lo as usize)
    }

    /// The white space before the first token of the line token `at` stands on.
    fn line_margin(&self, at: usize) -> usize {
        (0..=at).rev().find_map(|i| self.margin_of(i)).unwrap_or(0)
    }
}
