//! Text literals: escapes and `{expr}` interpolation.

use super::Lowerer;
use super::cx::{Cx, R};
use crate::error::IrError;
use crate::expr::*;
use spec_lang_syntax::ast::{self, TextLit};
use spec_lang_syntax::{Span, parse_expr};
use std::ops::Range;

/// A part of a text as it is written.
pub(super) enum Piece {
    Lit(String),
    Expr(ast::Expr),
}

impl Lowerer {
    /// Escapes `\n \t \\ \" \{ \u{...}`; `{expr}` interpolates (any data prints).
    pub(crate) fn lower_text(&mut self, cx: &mut Cx, t: &TextLit) -> R<Expr> {
        if let Some(p) = &t.prefix {
            return Err(IrError::unsupported(t.span, format!("the `{p}\"...\"` literal")));
        }
        let mut pieces = self.pieces(t)?;
        if let [] | [Piece::Lit(_)] = pieces.as_slice() {
            let text = if let Some(Piece::Lit(text)) = pieces.pop() { text } else { String::new() };
            return Ok(Expr::new(ExprKind::Text(text), t.span));
        }
        let part = |piece| match piece {
            Piece::Lit(text) => Ok(InterpPart::Lit(text)),
            Piece::Expr(e) => Ok(InterpPart::Expr(self.lower_expr(cx, &e)?)),
        };
        Ok(Expr::new(ExprKind::Interp(pieces.into_iter().map(part).collect::<R<_>>()?), t.span))
    }

    /// The parts of a text without a prefix, none of them empty.
    pub(super) fn pieces(&self, t: &TextLit) -> R<Vec<Piece>> {
        let file = t.span.file;
        let src = self.prog.sources.get(file).map_or("", |f| f.text.as_str());
        let at = |i: usize| t.raw_offset as usize + i;
        let mut pieces = Vec::new();
        let mut lit = String::new();
        let raw = &t.raw;
        let mut i = 0;
        while i < raw.len() {
            let rest = &raw[i..];
            let c = rest.chars().next().unwrap_or('\0');
            if c == '\\' {
                let (ch, len) = escape(rest).ok_or_else(|| {
                    let s = Span::new(file, u32::try_from(at(i)).unwrap_or(0), u32::try_from(at(i + 2)).unwrap_or(0));
                    IrError::unsupported(s, "this escape: `\\n \\t \\\\ \\\" \\{ \\u{...}`")
                })?;
                lit.push(ch);
                i += len;
            } else if c == '{' {
                let close = rest.find('}').ok_or_else(|| {
                    IrError::error(
                        "E-PARSE",
                        t.span,
                        "`{` opens an interpolation that never closes; write `\\{` for a brace",
                    )
                })?;
                if !lit.is_empty() {
                    pieces.push(Piece::Lit(std::mem::take(&mut lit)));
                }
                if rest[1..close].contains('\\') {
                    return Err(IrError::unsupported(t.span, "a backslash inside an interpolation"));
                }
                let e = parse_expr(file, src, at(i + 1), at(i + close)).map_err(|d| IrError::syntax(&d))?;
                pieces.push(Piece::Expr(e));
                i += close + 1;
            } else {
                lit.push(c);
                i += c.len_utf8();
            }
        }
        if !lit.is_empty() {
            pieces.push(Piece::Lit(lit));
        }
        Ok(pieces)
    }
}

/// Where in the raw text of a literal each interpolation is, without its braces. One that never closes is none: it is
/// refused where the text is lowered.
pub(crate) fn holes(raw: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(c) = raw.get(at..).and_then(|rest| rest.chars().next()) {
        at += match c {
            '\\' => raw.get(at..).and_then(escape).map_or(1, |(_, len)| len),
            '{' => match raw.get(at..).and_then(|rest| rest.find('}')) {
                Some(close) => {
                    out.push(at + 1..at + close);
                    close + 1
                }
                None => return out,
            },
            c => c.len_utf8(),
        };
    }
    out
}

/// The text a literal in a note stands for. It is a constant, so an interpolation in it is refused, as is an escape
/// the language does not have: the error says which, for `unsupported: {} in a note's text`.
pub fn note_text(raw: &str) -> Result<String, &'static str> {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(c) = rest.chars().next() {
        let (read, len) = match c {
            '{' => return Err("an interpolation (write `\\{` for a brace)"),
            '\\' => escape(rest).ok_or("an escape other than `\\n \\t \\\\ \\\" \\{ \\u{...}`")?,
            c => (c, c.len_utf8()),
        };
        out.push(read);
        rest = rest.get(len..).unwrap_or_default();
    }
    Ok(out)
}

/// `t` as a literal of the language: [`note_text`] gives it back.
pub fn quote(t: &str) -> String {
    let mut out = String::from("\"");
    for c in t.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '{' => out.push_str("\\{"),
            c if c.is_control() || c.is_whitespace() && c != ' ' => out.push_str(&format!("\\u{{{:X}}}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// One escape at the start of `s` (which starts with `\`): the character and the bytes used.
pub fn escape(s: &str) -> Option<(char, usize)> {
    let mut it = s.chars();
    it.next();
    match it.next()? {
        'n' => Some(('\n', 2)),
        't' => Some(('\t', 2)),
        '\\' => Some(('\\', 2)),
        '"' => Some(('"', 2)),
        '{' => Some(('{', 2)),
        'u' => {
            let body = s.get(2..)?.strip_prefix('{')?;
            let end = body.find('}')?;
            let n = u32::from_str_radix(body.get(..end)?, 16).ok()?;
            Some((char::from_u32(n)?, 4 + end))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{holes, note_text, quote};

    #[test]
    fn a_hole_is_what_stands_between_two_braces() {
        let found = |raw: &str| holes(raw).into_iter().map(|at| raw[at].to_string()).collect::<Vec<_>>();
        assert_eq!(found("seat {n} of \\{all}, {free(n)}é{x}"), ["n", "free(n)", "x"]);
        assert_eq!(found("\\u{41}{x}"), ["x"], "the braces of an escape are none");
        assert!(found("open {n").is_empty());
    }

    #[test]
    fn a_quoted_text_reads_as_itself() {
        for t in ["", "to do", "a\"b\\c", "{x}\n\t}", "\u{85}\u{a0}é\u{1F600}"] {
            let quoted = quote(t);
            let raw = quoted.strip_prefix('"').and_then(|q| q.strip_suffix('"')).unwrap();
            assert_eq!(note_text(raw).as_deref(), Ok(t), "{quoted}");
        }
        assert_eq!(quote("a\"{\u{85}"), r#""a\"\{\u{85}""#);
    }
}
