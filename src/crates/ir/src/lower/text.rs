//! Text literals: escapes and `{expr}` interpolation.

use super::Lowerer;
use super::cx::{Cx, R};
use crate::date::Date;
use crate::error::IrError;
use crate::expr::*;
use crate::patterns::Regex;
use crate::url::{Address, NoAddress};
use spec_lang_syntax::ast::{self, TextLit};
use spec_lang_syntax::{Span, parse_expr};
use spec_lang_world::Automaton;
use std::ops::Range;
use std::sync::Arc;

/// A part of a text as it is written.
pub(super) enum Piece {
    Lit(String),
    Expr(ast::Expr),
}

/// Of `"{xs.join(", ")}"`, which is the text `"{xs.join("`, and what follows it.
const ENDS_AT_A_QUOTE: &str = "a text ends at the next quote, also inside its braces: name the value before it, \
                               `let list = xs.join(\", \");`, then `\"{list}\"`";

impl Lowerer {
    /// Escapes `\n \t \\ \" \{ \u{...}`; `{expr}` interpolates (any data prints).
    pub(crate) fn lower_text(&mut self, cx: &mut Cx, t: &TextLit) -> R<Expr> {
        match t.prefix.as_deref() {
            None => {}
            Some("b") => return Ok(Expr::new(ExprKind::Lit(Lit::Bytes(bytes_of(t)?)), t.span)),
            Some("date") => return Ok(Expr::new(ExprKind::Lit(Lit::Date(date_of(t)?)), t.span)),
            Some("url") => return Ok(Expr::new(ExprKind::Lit(Lit::Url(url_of(t)?)), t.span)),
            Some("re") => return Ok(Expr::new(ExprKind::Lit(Lit::Regex(self.regex_of(t)?)), t.span)),
            Some(p) => return Err(no_prefix(p, t)),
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

    /// `re".."`; each text is compiled once.
    fn regex_of(&mut self, t: &TextLit) -> R<Arc<Regex>> {
        let patterns = &mut self.prog.patterns;
        match patterns.binary_search_by(|p| p.text.as_str().cmp(&t.raw)) {
            Ok(i) => Ok(patterns[i].clone()),
            Err(i) => {
                let pattern = Arc::new(Regex { text: t.raw.clone(), automaton: pattern_of(t)? });
                patterns.insert(i, pattern.clone());
                Ok(pattern)
            }
        }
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
                let (ch, len) = escape(rest).ok_or_else(|| no_escape(t, i, &TEXT))?;
                lit.push(ch);
                i += len;
            } else if c == '{' {
                let close = rest.find('}').ok_or_else(|| {
                    let what = "`{` opens an interpolation that never closes; write `\\{` for a brace";
                    let d = IrError::error("E-PARSE", t.span, what);
                    let line = src.get(t.span.hi as usize..).and_then(|rest| rest.lines().next()).unwrap_or("");
                    if line.contains('"') { d.with_note(ENDS_AT_A_QUOTE) } else { d }
                })?;
                if !lit.is_empty() {
                    pieces.push(Piece::Lit(std::mem::take(&mut lit)));
                }
                if rest[1..close].contains('\\') {
                    let what = "between the braces of a text stands an expression without a text of its own";
                    return Err(IrError::error("E-PARSE", inside(t, i..i + close + 1), what)
                        .with_note("name it before: `let list = xs.join(\", \");`, then `\"{list}\"`"));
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

/// The text a literal in a note stands for. A note is read and not run, so nothing is put into it.
pub(crate) fn note_literal(t: &TextLit) -> R<String> {
    note_text(&t.raw).map_err(|at| {
        if !t.raw[at..].starts_with('{') {
            return no_escape(t, at, &TEXT);
        }
        IrError::error(
            "E-NOTE-ARG",
            inside(t, at..at + 1),
            "the text of a note is said, not computed: no value is put into it",
        )
        .with_edit(inside(t, at..at + 1), "\\{")
    })
}

/// The text that `raw`, a literal without a value in it, stands for; else where the first `{` or the first escape is
/// that the language does not have.
pub fn note_text(raw: &str) -> Result<String, usize> {
    let mut out = String::with_capacity(raw.len());
    let mut at = 0;
    while let Some(c) = raw[at..].chars().next() {
        let (read, len) = match c {
            '{' => return Err(at),
            '\\' => escape(&raw[at..]).ok_or(at)?,
            c => (c, c.len_utf8()),
        };
        out.push(read);
        at += len;
    }
    Ok(out)
}

/// Where `at` of the raw text of `t` stands in its file.
fn inside(t: &TextLit, at: Range<usize>) -> Span {
    let place = |i: usize| t.raw_offset.saturating_add(u32::try_from(i).unwrap_or(u32::MAX));
    Span::new(t.span.file, place(at.start), place(at.end))
}

/// `f"n is {n}"` of Python, `r"a\b"` of others.
fn no_prefix(prefix: &str, t: &TextLit) -> IrError {
    let d = IrError::error("E-PARSE-LEX", t.span, format!("no literal begins with `{prefix}\"`"))
        .with_expected("`b`, `date`, `re`, `url`, or nothing before the quote", prefix);
    let word = Span { hi: t.span.lo + u32::try_from(prefix.len()).unwrap_or(0), ..t.span };
    if prefix == "f" {
        return d.with_edit(word, "").with_note("every text takes values in braces: `\"{n} cups\"`");
    }
    d
}

/// The escapes of a kind of literal, and how it writes the character of a number.
struct Escapes {
    all: &'static str,
    of: fn(u32) -> String,
}

const TEXT: Escapes = Escapes { all: r#"\n \t \\ \" \{ \u{..}"#, of: |c| format!("\\u{{{c:X}}}") };
const BYTES: Escapes = Escapes { all: r#"\n \t \\ \" \xNN"#, of: |c| format!("\\x{c:02x}") };

/// The escape at `at` is none of `escapes`: with the one to write where another language has it.
fn no_escape(t: &TextLit, at: usize, escapes: &Escapes) -> IrError {
    let rest = &t.raw[at..];
    let theirs = theirs(rest);
    let len = theirs.as_ref().map_or_else(|| rest.chars().take(2).map(char::len_utf8).sum(), |(_, len)| *len);
    let span = inside(t, at..at + len);
    let d = IrError::error("E-PARSE-LEX", span, format!("`{}` is no escape", &rest[..len]))
        .with_expected(format!("one of `{}`", escapes.all), &rest[..len]);
    match theirs {
        Some((c, _)) if matches!(c, ' '..='~') && !matches!(c, '"' | '\\' | '{') => d.with_edit(span, c),
        Some((c, _)) => d.with_edit(span, (escapes.of)(u32::from(c))),
        None => d,
    }
}

/// The character that the escape at the start of `s` is in C, JavaScript, Python or Rust, and the bytes used.
fn theirs(s: &str) -> Option<(char, usize)> {
    let number = |digits: &str, radix: u32| char::from_u32(u32::from_str_radix(digits, radix).ok()?);
    let hex = |n: usize| {
        let digits = s.get(2..2 + n).filter(|d| d.chars().all(|c| c.is_ascii_hexdigit()))?;
        Some((number(digits, 16)?, 2 + n))
    };
    match s.chars().nth(1)? {
        // `\033`: up to three digits of base eight.
        '0'..='7' => {
            let n = s[1..].chars().take(3).take_while(|c| ('0'..='7').contains(c)).count();
            Some((number(&s[1..1 + n], 8)?, 1 + n))
        }
        'a' => Some(('\x07', 2)),
        'b' => Some(('\x08', 2)),
        'v' => Some(('\x0b', 2)),
        'f' => Some(('\x0c', 2)),
        'r' => Some(('\r', 2)),
        'e' => Some(('\x1b', 2)),
        'x' => hex(2),
        'u' => hex(4),
        'U' => hex(8),
        c @ ('\'' | '`' | '/' | '$' | '}' | '#') => Some((c, 2)),
        _ => None,
    }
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

/// What `b"..."` holds.
fn bytes_of(t: &TextLit) -> R<Vec<u8>> {
    byte_literal(&t.raw).map_err(|bad| match bad.instead {
        Some(bytes) => {
            let span = inside(t, bad.at);
            let what = "only a character of printable ASCII stands for one byte";
            IrError::error("E-TYPE-MISMATCH", span, what).with_edit(span, bytes)
        }
        None => no_escape(t, bad.at.start, &BYTES),
    })
}

fn date_of(t: &TextLit) -> R<Date> {
    Date::read(&t.raw).map_err(|why| IrError::error("E-CLAIM", t.span, why))
}

fn url_of(t: &TextLit) -> R<String> {
    if t.raw.contains(['{', '}']) {
        return Err(IrError::error("E-CLAIM", t.span, "a Url is written out: no value is put into it"));
    }
    match Address::as_written(&t.raw) {
        // The standard leaves one in a query as it is; as source it would not read back.
        Ok(_) if t.raw.contains('\\') => Err(IrError::error("E-CLAIM", t.span, "a `\\` in a Url is written `%5C`")
            .with_edit(t.span, format!("url\"{}\"", t.raw.replace('\\', "%5C")))),
        Ok(_) => Ok(t.raw.clone()),
        Err((NoAddress::Unicode, _)) => {
            let what = "the host of a Url is written in ASCII, and none of its parts begins with `xn--`";
            Err(IrError::error("E-CLAIM", t.span, what).with_note(
                "which other names are hosts changes with the tables of Unicode; as a `Text` it is kept as it is",
            ))
        }
        Err((NoAddress::Wrong(why), form)) => {
            let no = IrError::error("E-CLAIM", t.span, why);
            Err(if let Some(form) = form { no.with_edit(t.span, format!("url\"{form}\"")) } else { no })
        }
    }
}

fn pattern_of(t: &TextLit) -> R<Automaton> {
    Automaton::compile(&t.raw).map_err(|e| {
        let at = |at: Range<usize>| {
            let at = [at.start, at.end].map(|i| t.raw_offset.saturating_add(u32::try_from(i).unwrap_or(u32::MAX)));
            Span::new(t.span.file, at[0], at[1])
        };
        let no = IrError::error("E-CLAIM", at(e.at), e.what);
        let no = e.instead.into_iter().fold(no, |no, (it, by)| no.with_edit(at(it), by));
        e.note.into_iter().fold(no, IrError::with_note)
    })
}

/// What stands in a literal of bytes and cannot.
struct BadByte {
    at: std::ops::Range<usize>,
    /// The bytes of a character that is not one, as the literal writes them. `None`: it is an escape that there is none of.
    instead: Option<String>,
}

/// The bytes of `b"raw"`: printable ASCII is itself, and nothing is interpolated.
fn byte_literal(raw: &str) -> Result<Vec<u8>, BadByte> {
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(c) = raw[i..].chars().next() {
        let bad = |len: usize, instead| BadByte { at: i..i + len, instead };
        let (byte, len) = match c {
            '\\' => byte_escape(&raw[i..]).ok_or_else(|| bad(raw[i..].len().min(2), None))?,
            ' '..='~' => (c as u8, 1),
            _ => {
                let mut buffer = [0; 4];
                let bytes = c.encode_utf8(&mut buffer).bytes();
                return Err(bad(c.len_utf8(), Some(bytes.map(|b| format!("\\x{b:02x}")).collect())));
            }
        };
        out.push(byte);
        i += len;
    }
    Ok(out)
}

/// One escape at the start of `s` (which starts with `\`): the byte and how much of `s` it is.
fn byte_escape(s: &str) -> Option<(u8, usize)> {
    match s.as_bytes().get(1)? {
        b'n' => Some((b'\n', 2)),
        b't' => Some((b'\t', 2)),
        b'\\' => Some((b'\\', 2)),
        b'"' => Some((b'"', 2)),
        b'x' => {
            let digits = s.get(2..4).filter(|d| d.bytes().all(|b| b.is_ascii_hexdigit()))?;
            Some((u8::from_str_radix(digits, 16).ok()?, 4))
        }
        _ => None,
    }
}

/// `b"ab\x00"`: bytes as source writes them.
pub fn quote_bytes(bytes: &[u8]) -> String {
    let one = |b: &u8| match b {
        b'"' => "\\\"".into(),
        b'\\' => "\\\\".into(),
        b'\n' => "\\n".into(),
        b'\t' => "\\t".into(),
        b' '..=b'~' => char::from(*b).to_string(),
        _ => format!("\\x{b:02x}"),
    };
    format!("b\"{}\"", bytes.iter().map(one).collect::<String>())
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
    use super::{byte_literal, holes, note_text, quote, quote_bytes};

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

    #[test]
    fn quoted_bytes_read_as_themselves() {
        let all: Vec<u8> = (0..=255).collect();
        for bytes in [&all[..], b"", b"a\"\\{x}\n\t\0"] {
            let quoted = quote_bytes(bytes);
            let raw = quoted.strip_prefix("b\"").and_then(|q| q.strip_suffix('"')).unwrap();
            assert_eq!(byte_literal(raw).ok().as_deref(), Some(bytes), "{quoted}");
        }
        for (raw, at, instead) in [("a\u{e9}", 1..3, Some("\\xc3\\xa9")), ("\\x1", 0..2, None), ("ab\\q", 2..4, None)] {
            let bad = byte_literal(raw).err().unwrap();
            assert_eq!((bad.at, bad.instead.as_deref()), (at, instead), "{raw}");
        }
    }
}
