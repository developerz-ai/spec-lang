//! Reading a text that is not a file but a part of a declaration: what an author writes to put in the place of another.
//!
//! Each kind of part is read as the grammar reads it where it stands, from the first word to the last. Where it is
//! put may still refuse it: a name that starts with a keyword is one word here and may be two behind a value.

use super::{PResult, Parser};
use crate::ast::{Arg, Arm, Body, Note, Param, Stmt};
use crate::lexer::lex;
use crate::span::FileId;
use crate::token::Punct;

/// `note*`.
pub fn parse_notes(file: FileId, src: &str) -> PResult<Vec<Note>> {
    whole(file, src, "a note", |p| p.until_eof(Parser::note_here))
}

/// `args`, without the brackets around them.
pub fn parse_args(file: FileId, src: &str) -> PResult<Vec<Arg>> {
    whole(file, src, "`,`", |p| p.listed(Parser::arg))
}

/// `param ("," param)* ","?`, without the brackets around them.
pub fn parse_params(file: FileId, src: &str) -> PResult<Vec<Param>> {
    whole(file, src, "`,`", |p| p.listed(Parser::param))
}

/// `stmt*`.
pub fn parse_stmts(file: FileId, src: &str) -> PResult<Vec<Stmt>> {
    whole(file, src, "a statement", |p| p.until_eof(Parser::stmt))
}

/// `arm*`.
pub fn parse_arms(file: FileId, src: &str) -> PResult<Vec<Arm>> {
    whole(file, src, "a match arm", |p| p.until_eof(Parser::arm))
}

/// `body`: what follows the `=` of a declaration.
pub fn parse_body(file: FileId, src: &str) -> PResult<Body> {
    whole(file, src, "nothing after the body", |p| p.body())
}

/// Read all of `src`; behind it only `more` could follow.
fn whole<T>(file: FileId, src: &str, more: &str, read: impl FnOnce(&mut Parser<'_>) -> PResult<T>) -> PResult<T> {
    let mut p = Parser::new(file, src, lex(file, src));
    let out = read(&mut p)?;
    // Errors inside a block do not end it: the first of them is the answer.
    if !p.errors.is_empty() {
        return Err(p.errors.swap_remove(0));
    }
    if p.at_eof() { Ok(out) } else { Err(p.expected(more)) }
}

impl Parser<'_> {
    fn note_here(&mut self) -> PResult<Note> {
        if self.is_punct(Punct::At) { self.note() } else { Err(self.expected("`@`")) }
    }

    fn until_eof<T>(&mut self, item: fn(&mut Self) -> PResult<T>) -> PResult<Vec<T>> {
        let mut out = Vec::new();
        while !self.at_eof() {
            out.push(item(self)?);
        }
        Ok(out)
    }

    /// `item ("," item)* ","?`, up to the end.
    fn listed<T>(&mut self, item: fn(&mut Self) -> PResult<T>) -> PResult<Vec<T>> {
        let mut out = vec![item(self)?];
        while self.eat_punct(Punct::Comma) && !self.at_eof() {
            out.push(item(self)?);
        }
        Ok(out)
    }
}
