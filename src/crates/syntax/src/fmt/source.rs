//! The words and comments of a parsed text, taken in order.
//!
//! The tree says how to lay a text out; the words come from here, each once
//! and in order, so no layout can lose, change or invent one. A comment comes
//! out with the first word after it, unless a list, a block or a file took it
//! first because it stands between two of its items.

use super::doc::Doc;
use crate::ast::Comment;
use crate::lexer::margin;
use crate::span::Span;
use crate::token::{Punct, Token, TokenKind, ascii_unit};
use crate::unicode::is_space;

pub(super) struct Source<'a> {
    src: &'a str,
    /// The words not taken yet.
    toks: std::slice::Iter<'a, Token>,
    comments: std::iter::Peekable<std::slice::Iter<'a, Comment>>,
}

/// Something of its own line inside a list, a block or a file.
pub(super) struct Lead<'a> {
    pub(super) doc: Doc<'a>,
    /// An empty line stands before it.
    pub(super) blank: bool,
}

impl<'a> Source<'a> {
    pub(super) fn new(src: &'a str, toks: &'a [Token], comments: &'a [Comment]) -> Self {
        Source { src, toks: toks.iter(), comments: comments.iter().peekable() }
    }

    fn next_at(&self) -> u32 {
        self.toks.as_slice().first().map_or(u32::MAX, |t| t.span.lo)
    }

    /// The next word is `p`.
    pub(super) fn at(&self, p: Punct) -> bool {
        self.toks.as_slice().first().is_some_and(|t| t.kind == TokenKind::Punct(p))
    }

    /// The next word, after the comments that stand before it.
    pub(super) fn word(&mut self) -> Doc<'a> {
        let mut docs = Vec::new();
        let at = self.next_at();
        while let Some(c) = self.comments.next_if(|c| c.span.lo < at) {
            docs.push(Doc::Comment { text: &c.text, own_line: c.own_line });
        }
        let word = self.separator();
        if docs.is_empty() {
            return word;
        }
        docs.push(word);
        docs.into()
    }

    /// The next word alone: a comment before a `,` or a `;` comes out after it.
    pub(super) fn separator(&mut self) -> Doc<'a> {
        let Some(t) = self.toks.next() else { return Doc::text("") };
        let text = self.src.get(t.span.lo as usize..t.span.hi as usize).unwrap_or("");
        match t.kind {
            TokenKind::Punct(p) => Doc::text(p.ascii()),
            TokenKind::Num => Doc::text(ascii_unit(text)),
            _ => Doc::text(text),
        }
    }

    /// The comment on the line of the word last taken.
    pub(super) fn trailing(&mut self) -> Option<Doc<'a>> {
        let at = self.next_at();
        let c = self.comments.next_if(|c| c.span.lo < at && !c.own_line)?;
        Some(Doc::Comment { text: &c.text, own_line: false })
    }

    /// The next comment, if it stands before the next word.
    pub(super) fn leading(&mut self) -> Option<Lead<'a>> {
        let at = self.next_at();
        let c = self.comments.next_if(|c| c.span.lo < at)?;
        let doc = Doc::Comment { text: &c.text, own_line: true };
        Some(Lead { doc, blank: self.blank_before(c.span.lo) })
    }

    /// An empty line stands before the next word.
    pub(super) fn blank(&self) -> bool {
        self.blank_before(self.next_at())
    }

    /// A comment stands inside `span`.
    pub(super) fn has_comment(&self, span: Span) -> bool {
        let mut inside = self.comments.clone().skip_while(|c| c.span.lo < span.lo);
        inside.next().is_some_and(|c| c.span.hi <= span.hi)
    }

    fn blank_before(&self, at: u32) -> bool {
        let before = self.src.get(..at as usize).unwrap_or("");
        let lines = before.chars().rev().take_while(|&c| is_space(c)).filter(|&c| c == '\n').count();
        lines > 1 && margin(self.src, at as usize).is_some()
    }
}
