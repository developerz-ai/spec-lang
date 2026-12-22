//! The two layouts. Both are one walk of the value, as deep as the value is.

use crate::{Json, Object};
use std::fmt::{Display, Formatter, Result, Write};

/// One line without spaces; with `{:#}`, the layout of [`Json::pretty`] without the line break at its end.
impl Display for Json {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        if f.alternate() { pretty(self, f, 0) } else { compact(self, f) }
    }
}

/// As [`Json`] prints it.
impl Display for Object {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        if f.alternate() { pretty_object(self, f, 0) } else { compact_object(self, f) }
    }
}

impl Json {
    /// For a file people read and diff: two spaces a level, an array or
    /// object of scalars on one line, a line break at the end.
    pub fn pretty(&self) -> String {
        format!("{self:#}\n")
    }
}

impl Object {
    /// As [`Json::pretty`].
    pub fn pretty(&self) -> String {
        format!("{self:#}\n")
    }
}

fn compact(v: &Json, out: &mut impl Write) -> Result {
    match v {
        Json::Arr(items) => {
            out.write_char('[')?;
            for (i, item) in items.iter().enumerate() {
                out.write_str(if i > 0 { "," } else { "" })?;
                compact(item, out)?;
            }
            out.write_char(']')
        }
        Json::Obj(members) => compact_object(members, out),
        Json::Null => out.write_str("null"),
        Json::Bool(b) => write!(out, "{b}"),
        Json::Int(n) => write!(out, "{n}"),
        Json::Num(n) => out.write_str(n.as_str()),
        Json::Str(s) => write_text(s, out),
    }
}

fn compact_object(members: &Object, out: &mut impl Write) -> Result {
    out.write_char('{')?;
    for (i, (key, value)) in members.iter().enumerate() {
        out.write_str(if i > 0 { "," } else { "" })?;
        write_text(key, out)?;
        out.write_char(':')?;
        compact(value, out)?;
    }
    out.write_char('}')
}

fn pretty(v: &Json, out: &mut impl Write, depth: usize) -> Result {
    match v {
        Json::Arr(items) => {
            let flat = items.iter().all(Json::is_scalar);
            group(out, depth, flat, ['[', ']'], items.iter(), |item, out| pretty(item, out, depth + 1))
        }
        Json::Obj(members) => pretty_object(members, out, depth),
        scalar => compact(scalar, out),
    }
}

fn pretty_object(members: &Object, out: &mut impl Write, depth: usize) -> Result {
    let flat = members.iter().all(|(_, v)| v.is_scalar());
    group(out, depth, flat, ['{', '}'], members.iter(), |(key, value), out| {
        write_text(key, out)?;
        out.write_str(": ")?;
        pretty(value, out, depth + 1)
    })
}

/// Items between brackets: on one line when `flat`, else one a line.
fn group<T, W: Write>(
    out: &mut W,
    depth: usize,
    flat: bool,
    [open, close]: [char; 2],
    items: impl Iterator<Item = T>,
    one: impl Fn(T, &mut W) -> Result,
) -> Result {
    let line = |out: &mut W, depth: usize| write!(out, "\n{:1$}", "", 2 * depth);
    out.write_char(open)?;
    for (i, item) in items.enumerate() {
        match (i, flat) {
            (0, true) => {}
            (_, true) => out.write_str(", ")?,
            (0, false) => line(out, depth + 1)?,
            (_, false) => {
                out.write_char(',')?;
                line(out, depth + 1)?;
            }
        }
        one(item, out)?;
    }
    if !flat {
        line(out, depth)?;
    }
    out.write_char(close)
}

/// Escapes what JSON must have escaped and nothing else: other characters stand as they are.
fn write_text(s: &str, out: &mut impl Write) -> Result {
    out.write_char('"')?;
    for c in s.chars() {
        match c {
            '"' => out.write_str("\\\"")?,
            '\\' => out.write_str("\\\\")?,
            '\n' => out.write_str("\\n")?,
            '\r' => out.write_str("\\r")?,
            '\t' => out.write_str("\\t")?,
            c if c < ' ' => write!(out, "\\u{:04x}", u32::from(c))?,
            c => out.write_char(c)?,
        }
    }
    out.write_char('"')
}
