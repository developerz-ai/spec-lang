//! Tokens to AST, by recursive descent over the grammar's precedence levels.
//!
//! # Words
//!
//! A word is what it is wherever it stands: one of [`RESERVED`](crate::token::RESERVED) is that word of the grammar and
//! never a name, and `elseb` is one name, not two words.
//!
//! # After an error
//!
//! [`parse_all`] reports the error and goes on at the next declaration,
//! statement or arm, found by its place on the line ([`recover`]). What was
//! read around an error is dropped, never repaired: a text with an error
//! has at least one [`Diagnostic`], and [`parse_file`] refuses it.

mod decl;
mod expr;
mod nearest;
mod part;
mod recover;
mod stmt;
mod theirs;

pub use part::{parse_args, parse_arms, parse_body, parse_notes, parse_params, parse_stmts};

use crate::ast::{Expr, File, Ident};
use crate::diag::Diagnostic;
use crate::lexer::{comments, lex, lex_from};
use crate::span::{FileId, Span};
use crate::token::{LexError, Punct, Token, TokenKind, is_reserved};

pub type PResult<T> = Result<T, Diagnostic>;

/// How deep a text may nest: parentheses, blocks, prefix operators, and each
/// step of `a + b + c`. Every later stage walks the tree by recursion, so the
/// parser is where its height is bounded.
pub const MAX_DEPTH: u32 = 1000;

/// A declaration, its body and what stands in it are levels too, but no nesting.
const LEVELS: u32 = MAX_DEPTH + 3;

/// Parse a whole `.slg` text: its tree, or its first error.
pub fn parse_file(file: FileId, src: &str) -> PResult<File> {
    let (tree, errors) = parse_all(file, src);
    errors.into_iter().next().map_or(Ok(tree), Err)
}

/// Parse a whole `.slg` text and report every error of it, in source order.
/// The tree holds the declarations, statements and arms that parsed.
pub fn parse_all(file: FileId, src: &str) -> (File, Vec<Diagnostic>) {
    let read = read(file, src, true);
    (read.file, read.errors)
}

/// What [`read`] made of a text.
pub(crate) struct Read {
    pub(crate) file: File,
    /// The words of the text, then the end of input. Only white space and comments stand between them.
    pub(crate) toks: Vec<Token>,
    pub(crate) errors: Vec<Diagnostic>,
}

/// `suggest` adds the nearest legal form to the errors, which costs time only when there are any.
pub(crate) fn read(file: FileId, src: &str, suggest: bool) -> Read {
    let mut p = Parser::new(file, src, lex(file, src));
    p.suggest = suggest;
    let mut tree = p.file();
    tree.comments = comments(file, src, &p.toks);
    Read { file: tree, toks: p.toks, errors: p.errors }
}

/// Parse one expression that spans `src[start..end]` and nothing else: the
/// inside of a `{...}` interpolation. Offsets stay those of `src`.
pub fn parse_expr(file: FileId, src: &str, start: usize, end: usize) -> PResult<Expr> {
    let head = src.get(..end).unwrap_or("");
    let mut p = Parser::new(file, head, lex_from(file, head, start));
    let e = p.expr()?;
    if !p.at_eof() {
        let e = p.expected("the end of the interpolated expression");
        // `"{x:.2f}"` of Python.
        return Err(if p.is_punct(Punct::Colon) {
            e.with_help("a value prints as it is, and how many places it has is its type: `Decimal[2]`")
        } else {
            e
        });
    }
    Ok(e)
}

struct Parser<'a> {
    file: FileId,
    src: &'a str,
    toks: Vec<Token>,
    pos: usize,
    /// Levels open around the cursor.
    depth: u32,
    /// The deepest level reached since the innermost [`Parser::spine`] began.
    deepest: u32,
    errors: Vec<Diagnostic>,
    /// Look for the nearest legal form of an error.
    suggest: bool,
    /// What recovery and the nearest legal form need to know of the text read so far.
    trail: recover::Trail,
}

impl<'a> Parser<'a> {
    fn new(file: FileId, src: &'a str, toks: Vec<Token>) -> Self {
        Parser {
            file,
            src,
            toks,
            pos: 0,
            depth: 0,
            deepest: 0,
            errors: Vec::new(),
            suggest: false,
            trail: recover::Trail::default(),
        }
    }

    /// Read something one level below what is being read.
    fn nest<T>(&mut self, read: impl FnOnce(&mut Self) -> PResult<T>) -> PResult<T> {
        self.depth += 1;
        self.deepest = self.deepest.max(self.depth);
        let out = if self.depth > LEVELS { Err(self.too_deep()) } else { read(self) };
        self.depth -= 1;
        out
    }

    /// Read a chain that grows to the left, as `a + b + c` or `a.b(c)`: before
    /// each step, [`Parser::grow`] puts everything read so far one level lower.
    fn spine<T>(&mut self, read: impl FnOnce(&mut Self) -> PResult<T>) -> PResult<T> {
        let outer = std::mem::replace(&mut self.deepest, self.depth);
        let out = read(self);
        self.deepest = self.deepest.max(outer);
        out
    }

    fn grow(&mut self) -> PResult<()> {
        self.deepest += 1;
        if self.deepest > LEVELS { Err(self.too_deep()) } else { Ok(()) }
    }

    fn too_deep(&mut self) -> Diagnostic {
        self.trail.abandon();
        Diagnostic::parse(self.tok().span, format!("nested more than {MAX_DEPTH} deep"))
    }

    fn tok(&self) -> Token {
        self.tok_at(0)
    }

    fn tok_at(&self, n: usize) -> Token {
        let last = self.toks.len().saturating_sub(1);
        self.toks
            .get((self.pos + n).min(last))
            .copied()
            .unwrap_or(Token { kind: TokenKind::Eof, span: Span::new(self.file, 0, 0) })
    }

    fn text_of(&self, t: Token) -> &'a str {
        self.src.get(t.span.lo as usize..t.span.hi as usize).unwrap_or("")
    }

    fn bump(&mut self) -> Token {
        let t = self.tok();
        if t.kind != TokenKind::Eof {
            self.pos += 1;
        }
        t
    }

    fn at_eof(&self) -> bool {
        self.tok().kind == TokenKind::Eof
    }

    fn prev_span(&self) -> Span {
        match self.pos.checked_sub(1).and_then(|i| self.toks.get(i)) {
            Some(t) => t.span,
            None => self.tok().span,
        }
    }

    fn span_from(&self, lo: Span) -> Span {
        lo.to(self.prev_span())
    }

    fn is_punct(&self, p: Punct) -> bool {
        self.tok().kind == TokenKind::Punct(p)
    }

    fn eat_punct(&mut self, p: Punct) -> bool {
        if self.is_punct(p) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expect_punct(&mut self, p: Punct) -> PResult<Span> {
        if self.is_punct(p) { Ok(self.bump().span) } else { Err(self.expected(&format!("`{}`", p.ascii()))) }
    }

    /// The current token is exactly the word `kw`.
    fn is_kw(&self, kw: &str) -> bool {
        let t = self.tok();
        t.kind == TokenKind::Word && self.text_of(t) == kw
    }

    fn eat_kw(&mut self, kw: &str) -> bool {
        if self.is_kw(kw) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    /// The word at the cursor, when it is a name.
    fn name(&self) -> Option<&'a str> {
        let t = self.tok();
        let word = self.text_of(t);
        (t.kind == TokenKind::Word && !is_reserved(word)).then_some(word)
    }

    /// `NAME`.
    fn expect_name(&mut self) -> PResult<Ident> {
        let Some(name) = self.name() else { return Err(self.no_name()) };
        Ok(Ident { name: name.to_string(), span: self.bump().span })
    }

    /// The error of a place where only a name can stand.
    fn no_name(&self) -> Diagnostic {
        let (t, e) = (self.tok(), self.expected("a name"));
        let word = self.text_of(t);
        // `let mut x` and `static mut X` have a nearest legal form of their own.
        let before = || self.pos.checked_sub(1).map(|i| self.text_of(self.nth(i)));
        let is_let_mut = || word == "mut" && matches!(before(), Some("let" | "static"));
        if t.kind != TokenKind::Word || is_let_mut() {
            return e;
        }
        e.with_help(format!("`{word}` is a reserved word and names nothing: `{word}_` can"))
    }

    fn describe(&self, t: Token) -> String {
        match t.kind {
            TokenKind::Eof => "end of input".to_string(),
            TokenKind::Word if is_reserved(self.text_of(t)) => format!("`{}`", self.text_of(t)),
            TokenKind::Word => format!("name `{}`", self.text_of(t)),
            TokenKind::Num => format!("number `{}`", self.text_of(t)),
            TokenKind::Text => format!("text {}", self.text_of(t)),
            TokenKind::Punct(_) | TokenKind::Error(_) => format!("`{}`", self.text_of(t)),
        }
    }

    fn expected(&self, what: &str) -> Diagnostic {
        let t = self.tok();
        match t.kind {
            TokenKind::Error(LexError::UnexpectedChar) => {
                let c = self.text_of(t).chars().next().unwrap_or('?');
                return Diagnostic::lex(t.span, format!("unexpected character {c:?}"));
            }
            TokenKind::Error(LexError::UnterminatedText) => {
                return Diagnostic::lex(t.span, "text literal does not end on its line");
            }
            _ => {}
        }
        Diagnostic::parse(t.span, format!("expected {what}, found {}", self.describe(t)))
    }

    /// `file: use* decl*`.
    fn file(&mut self) -> File {
        let lo = self.tok().span;
        let mut uses = Vec::new();
        while self.is_kw("use") {
            uses.extend(self.top_level(Self::use_decl));
        }
        let mut decls = Vec::new();
        while !self.at_eof() {
            decls.extend(self.top_level(Self::decl));
        }
        File { uses, decls, comments: Vec::new(), span: lo.to(self.tok().span) }
    }
}

#[cfg(test)]
mod tests;
