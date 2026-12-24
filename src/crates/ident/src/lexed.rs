//! A declaration's lexemes, cut into its notes, what the grammar puts before its body, and its body. What stands in the
//! braces of a type is declared there: its lexemes are its own, and none of the type.

use crate::pieces::{Context, Piece, Reader};
use spec_lang_ir::{DeclRef, Program};
use spec_lang_syntax::lexer::lex_from;
use spec_lang_syntax::token::{Punct, Token, TokenKind};
use spec_lang_syntax::{FileId, Span};
use std::ops::Range;

/// The lexemes of one declaration.
#[derive(Debug)]
pub(crate) struct Lexed<'p> {
    pub(crate) p: &'p Program,
    pub(crate) file: FileId,
    /// Its file, up to its end.
    pub(crate) src: &'p str,
    pub(crate) toks: Vec<Token>,
    /// `note*`: the name of each, and where its lexemes are.
    notes: Vec<(String, Range<usize>)>,
    /// `"pub"? path NAME generics? params? result?`.
    pub(crate) head: Range<usize>,
}

impl<'p> Lexed<'p> {
    pub(crate) fn of(p: &'p Program, decl: DeclRef) -> Self {
        let Span { file, lo, hi } = p.info(decl).span;
        let src = p.sources.get(file).map_or("", |f| f.text.as_str());
        let src = src.get(..hi as usize).unwrap_or("");
        let mut toks = lex_from(file, src, lo as usize);
        toks.retain(|t| t.kind != TokenKind::Eof && p.is_of(decl, t.span));
        let mut lexed = Lexed { p, file, src, toks, notes: Vec::new(), head: 0..0 };
        let mut at = 0;
        while lexed.is(at, Punct::At) {
            let end = lexed.note_end(at);
            lexed.notes.push((lexed.note_name(at), at..end));
            at = end;
        }
        lexed.head = at..lexed.head_end(at);
        lexed
    }

    /// How many lexemes it has, every note included.
    pub(crate) fn count(&self) -> usize {
        self.toks.len()
    }

    /// Its notes, the name of each and where its lexemes are.
    pub(crate) fn notes(&self) -> &[(String, Range<usize>)] {
        &self.notes
    }

    /// Whether it has a note of this name.
    pub(crate) fn has(&self, note: &str) -> bool {
        self.notes.iter().any(|(name, _)| name == note)
    }

    /// The declaration but its notes of these names.
    pub(crate) fn but(&self, notes: &[&str], cx: &Context<'p>) -> Vec<Piece<'p>> {
        let mut reader = Reader::new(self, cx);
        self.notes
            .iter()
            .filter(|(name, _)| !notes.contains(&name.as_str()))
            .for_each(|(_, at)| reader.read(at.clone()));
        reader.read(self.head.clone());
        reader.read(self.head.end..self.toks.len());
        reader.out
    }

    /// The notes of these names, then the head: what stands in an interface.
    pub(crate) fn signature(&self, cx: &Context<'p>, notes: &[&str]) -> Vec<Piece<'p>> {
        let mut reader = Reader::new(self, cx);
        self.notes
            .iter()
            .filter(|(name, _)| notes.contains(&name.as_str()))
            .for_each(|(_, at)| reader.read(at.clone()));
        reader.read(self.head.clone());
        reader.out
    }

    /// Its `@why`, as written.
    pub(crate) fn why(&self) -> impl Iterator<Item = &'p str> {
        let toks = self.notes.iter().filter(|(name, _)| name == "why").flat_map(|(_, at)| &self.toks[at.clone()]);
        toks.map(|t| self.text(t.span))
    }

    pub(crate) fn text(&self, span: Span) -> &'p str {
        self.src.get(span.lo as usize..span.hi as usize).unwrap_or("")
    }

    fn is(&self, at: usize, p: Punct) -> bool {
        self.toks.get(at).is_some_and(|t| t.kind == TokenKind::Punct(p))
    }

    /// The end of the path that starts at `at`: `NAME ("." NAME)*`.
    fn path_end(&self, at: usize) -> usize {
        let mut end = at + 1;
        while self.is(end, Punct::Dot) {
            end += 2;
        }
        end.min(self.toks.len())
    }

    fn note_name(&self, at: usize) -> String {
        self.toks[at + 1..self.path_end(at + 1).max(at + 1)].iter().map(|t| self.text(t.span)).collect()
    }

    fn note_end(&self, at: usize) -> usize {
        let end = self.path_end(at + 1);
        if self.is(end, Punct::LParen) { self.after_group(end) } else { end }
    }

    /// Behind the bracket that closes the one at `open`.
    fn after_group(&self, open: usize) -> usize {
        let mut depth = 0usize;
        for (i, t) in self.toks.iter().enumerate().skip(open) {
            match t.kind {
                TokenKind::Punct(Punct::LParen | Punct::LBracket | Punct::LBrace) => depth += 1,
                TokenKind::Punct(Punct::RParen | Punct::RBracket | Punct::RBrace) => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                return i + 1;
            }
        }
        self.toks.len()
    }

    /// Where the tail starts, outside every bracket: `;`, `= body` or `{ children }`.
    fn head_end(&self, mut at: usize) -> usize {
        while let Some(t) = self.toks.get(at) {
            at = match t.kind {
                TokenKind::Punct(Punct::Eq | Punct::Semi | Punct::LBrace) => return at,
                TokenKind::Punct(Punct::LParen | Punct::LBracket) => self.after_group(at),
                _ => at + 1,
            };
        }
        at
    }
}
