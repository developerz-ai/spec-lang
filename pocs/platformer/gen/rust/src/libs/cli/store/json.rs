//! The store's bytes: strict JSON read into a tree, then into plain data by the states' declared types; and the
//! canonical writer. What each type is written as says `libs/cli/real/README.md`, for every language.

use super::journal;
use crate::rt::Int;
use crate::rt::data::{Data, Shape, Ty};
use std::collections::HashSet;

/// The largest integer the store carries: 2^53.
pub const LIMIT: Int = 1 << 53;

/// How many arrays and objects may stand one in another. It bounds the reader's recursion, so the writer keeps to it.
const MAX_DEPTH: usize = 64;

#[derive(Debug)]
pub enum Json {
    Null,
    Bool(bool),
    /// The literal as written.
    Number(String),
    Text(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

/// What is wrong with a text that is no document: it is none of JSON, one object has a key twice, or it nests too deep.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    Syntax,
    Duplicate,
    Deep,
}

struct Reader<'a> {
    text: &'a [u8],
    at: usize,
    problem: Problem,
}

impl Reader<'_> {
    fn white(&mut self) {
        while matches!(self.text.get(self.at), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.at += 1;
        }
    }

    fn eat(&mut self, b: u8) -> bool {
        self.white();
        let hit = self.text.get(self.at) == Some(&b);
        if hit {
            self.at += 1;
        }
        hit
    }

    fn word(&mut self, w: &str) -> Option<()> {
        self.text[self.at..].starts_with(w.as_bytes()).then(|| self.at += w.len())
    }

    fn value(&mut self, depth: usize) -> Option<Json> {
        if depth > MAX_DEPTH {
            self.problem = Problem::Deep;
            return None;
        }
        self.white();
        match self.text.get(self.at)? {
            b'n' => self.word("null").map(|()| Json::Null),
            b't' => self.word("true").map(|()| Json::Bool(true)),
            b'f' => self.word("false").map(|()| Json::Bool(false)),
            b'"' => self.string().map(Json::Text),
            b'[' => {
                self.at += 1;
                let mut items = Vec::new();
                if self.eat(b']') {
                    return Some(Json::Array(items));
                }
                loop {
                    items.push(self.value(depth + 1)?);
                    if self.eat(b']') {
                        return Some(Json::Array(items));
                    }
                    if !self.eat(b',') {
                        return None;
                    }
                }
            }
            b'{' => {
                self.at += 1;
                let mut members: Vec<(String, Json)> = Vec::new();
                let mut keys = HashSet::new();
                if self.eat(b'}') {
                    return Some(Json::Object(members));
                }
                loop {
                    self.white();
                    let key = self.string()?;
                    if !keys.insert(key.clone()) {
                        self.problem = Problem::Duplicate;
                        return None;
                    }
                    if !self.eat(b':') {
                        return None;
                    }
                    members.push((key, self.value(depth + 1)?));
                    if self.eat(b'}') {
                        return Some(Json::Object(members));
                    }
                    if !self.eat(b',') {
                        return None;
                    }
                }
            }
            _ => self.number().map(Json::Number),
        }
    }

    /// One digit or more.
    fn digits(&mut self) -> Option<()> {
        let start = self.at;
        while self.text.get(self.at).is_some_and(u8::is_ascii_digit) {
            self.at += 1;
        }
        (self.at > start).then_some(())
    }

    fn number(&mut self) -> Option<String> {
        let start = self.at;
        if self.text.get(self.at) == Some(&b'-') {
            self.at += 1;
        }
        if self.text.get(self.at) == Some(&b'0') {
            self.at += 1;
        } else {
            self.digits()?;
        }
        if self.text.get(self.at) == Some(&b'.') {
            self.at += 1;
            self.digits()?;
        }
        if matches!(self.text.get(self.at), Some(b'e' | b'E')) {
            self.at += 1;
            if matches!(self.text.get(self.at), Some(b'+' | b'-')) {
                self.at += 1;
            }
            self.digits()?;
        }
        std::str::from_utf8(&self.text[start..self.at]).ok().map(str::to_string)
    }

    fn string(&mut self) -> Option<String> {
        if self.text.get(self.at) != Some(&b'"') {
            return None;
        }
        self.at += 1;
        let mut out: Vec<u8> = Vec::new();
        loop {
            match *self.text.get(self.at)? {
                b'"' => {
                    self.at += 1;
                    return String::from_utf8(out).ok();
                }
                b'\\' => {
                    self.at += 1;
                    let c = match *self.text.get(self.at)? {
                        b'"' => '"',
                        b'\\' => '\\',
                        b'/' => '/',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'u' => {
                            self.at += 1;
                            let c = self.unicode()?;
                            out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
                            continue;
                        }
                        _ => return None,
                    };
                    self.at += 1;
                    out.push(c as u8);
                }
                b if b < 0x20 => return None,
                b => {
                    out.push(b);
                    self.at += 1;
                }
            }
        }
    }

    fn hex4(&mut self) -> Option<u32> {
        let digits = std::str::from_utf8(self.text.get(self.at..self.at + 4)?).ok()?;
        if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        self.at += 4;
        u32::from_str_radix(digits, 16).ok()
    }

    /// `XXXX` or a surrogate pair `XXXX\uXXXX`; a lone surrogate names no character.
    fn unicode(&mut self) -> Option<char> {
        let first = self.hex4()?;
        let code = if (0xD800..0xDC00).contains(&first) {
            self.word("\\u")?;
            let second = self.hex4()?;
            if !(0xDC00..0xE000).contains(&second) {
                return None;
            }
            0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00)
        } else {
            first
        };
        char::from_u32(code)
    }
}

/// The members of an object, by name.
pub type Members = [(String, Json)];

/// The whole of a document.
pub fn parse(bytes: &[u8]) -> Result<Json, Problem> {
    let mut r = Reader { text: bytes, at: 0, problem: Problem::Syntax };
    let v = r.value(0).ok_or(r.problem)?;
    r.white();
    if r.at == bytes.len() { Ok(v) } else { Err(Problem::Syntax) }
}

impl Json {
    pub fn members(&self) -> Option<&Members> {
        if let Json::Object(members) = self { Some(members) } else { None }
    }
}

pub fn member<'a>(members: &'a Members, key: &str) -> Option<&'a Json> {
    members.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

/// A whole number as it is written: no `+`, no zero before it, no `-0`.
fn whole(text: &str) -> Option<Int> {
    text.parse().ok().filter(|n: &Int| n.to_string() == text)
}

/// Why JSON is no value of a type, and at which part of what was read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unfit {
    pub why: String,
    pub at: String,
}

/// How a value is read, and where it stands in what was read: `lines[2].sku`.
#[derive(Clone, Debug)]
pub struct Reading {
    at: String,
    /// From somebody who asks: what it claims is checked where it stands, and an `Option` that is left out is `none`. A
    /// store has every field, and its states are checked whole.
    is_asked: bool,
}

impl Reading {
    /// Of a parameter that somebody outside says.
    pub fn asked(name: &str) -> Self {
        Reading { at: name.to_string(), is_asked: true }
    }

    fn under(&self, name: &str) -> Self {
        let at = if self.at.is_empty() { name.to_string() } else { format!("{}.{name}", self.at) };
        Reading { at, ..*self }
    }

    fn item(&self, i: usize) -> Self {
        Reading { at: format!("{}[{i}]", self.at), ..*self }
    }

    pub fn unfit(&self, why: impl Into<String>) -> Unfit {
        Unfit { why: why.into(), at: self.at.clone() }
    }

    fn not_a(&self, ty: &Ty) -> Unfit {
        self.unfit(format!("expected {}", ty.wanted))
    }
}

/// The value of `ty` that a store holds as this.
pub fn decode(v: &Json, ty: &'static Ty) -> Option<Data> {
    read(v, ty, &Reading { at: String::new(), is_asked: false }).ok()
}

/// The value of `ty` that it is written as.
pub fn read(v: &Json, ty: &'static Ty, from: &Reading) -> Result<Data, Unfit> {
    let d = value(v, ty, from)?;
    if from.is_asked && !(ty.admits)(&d) { Err(from.not_a(ty)) } else { Ok(d) }
}

fn value(v: &Json, ty: &'static Ty, from: &Reading) -> Result<Data, Unfit> {
    let no = || from.not_a(ty);
    let items = |xs: &[Json], t: &'static Ty| -> Result<Vec<Data>, Unfit> {
        xs.iter().enumerate().map(|(i, x)| read(x, t, &from.item(i))).collect()
    };
    Ok(match (&ty.shape, v) {
        (Shape::Unit, Json::Null) => Data::Unit,
        (Shape::Bool, Json::Bool(b)) => Data::Bool(*b),
        (Shape::Int, Json::Number(n)) => {
            // One with a fraction or an exponent is none.
            if n.contains(['.', 'e', 'E']) {
                return Err(no());
            }
            let whole = n.parse().ok().filter(|n: &Int| n.abs() <= LIMIT);
            Data::Int(whole.ok_or_else(|| from.unfit("an integer beyond 2^53"))?)
        }
        (Shape::Text, Json::Text(t)) => Data::Text(t.clone()),
        (Shape::Time(_), Json::Text(t)) => Data::Time(whole(t).ok_or_else(no)?),
        (Shape::Option(_), Json::Null) => Data::None,
        (Shape::Option(t), Json::Object(members)) if nullable(t) => match members.as_slice() {
            [(some, v)] if some == SOME => Data::Some(Box::new(read(v, t, from)?)),
            _ => return Err(no()),
        },
        (Shape::Option(t), v) if !nullable(t) => Data::Some(Box::new(read(v, t, from)?)),
        (Shape::List(t), Json::Array(xs)) => Data::List(items(xs, t)?),
        (Shape::Set(t), Json::Array(xs)) => {
            let all = items(xs, t)?;
            if from.is_asked && again(all.iter(), t).is_some() {
                return Err(from.unfit("an element twice"));
            }
            Data::Set(all)
        }
        (Shape::Tuple(ts), Json::Array(xs)) if ts.len() == xs.len() => {
            let each = ts.iter().zip(xs).enumerate();
            Data::Tuple(each.map(|(i, (t, x))| read(x, t, &from.item(i))).collect::<Result<_, _>>()?)
        }
        (Shape::Map(k, val), Json::Array(xs)) => map(k, val, xs, from)?,
        (Shape::Record(fields), Json::Object(members)) => Data::Record(record(fields, members, from)?),
        (Shape::Sum(variants), Json::Text(name)) => match variants.iter().find(|(n, _)| n == name) {
            Some((n, [])) => Data::Variant(n, Vec::new()),
            _ => return Err(no()),
        },
        (Shape::Sum(variants), Json::Object(members)) => {
            let [(name, Json::Object(inner))] = members.as_slice() else { return Err(no()) };
            let of = variants.iter().find(|(n, fields)| n == name && !fields.is_empty());
            let (n, fields) = of.ok_or_else(no)?;
            Data::Variant(n, record(fields, inner, &from.under(name))?)
        }
        (Shape::Journal(of), Json::Array(xs)) => {
            Data::Map(xs.iter().map(|x| journal::decode(x, of)).collect::<Option<_>>().ok_or_else(no)?)
        }
        _ => return Err(no()),
    })
}

fn record(
    fields: &'static [(&'static str, &'static Ty)],
    members: &Members,
    from: &Reading,
) -> Result<Vec<(&'static str, Data)>, Unfit> {
    if let Some((name, _)) = members.iter().find(|(k, _)| fields.iter().all(|(name, _)| name != k)) {
        return Err(from.under(name).unfit("no field of this record"));
    }
    let mut out = Vec::with_capacity(fields.len());
    for (name, t) in fields {
        let at = from.under(name);
        out.push((
            *name,
            match member(members, name) {
                Some(x) => read(x, t, &at)?,
                None if from.is_asked && matches!(t.shape, Shape::Option(_)) => Data::None,
                None => return Err(at.unfit(format!("missing: {}", t.wanted))),
            },
        ));
    }
    Ok(out)
}

fn map(key: &'static Ty, val: &'static Ty, xs: &[Json], from: &Reading) -> Result<Data, Unfit> {
    let mut out = Vec::with_capacity(xs.len());
    for (i, x) in xs.iter().enumerate() {
        let at = from.item(i);
        out.push(match (x, key_field(key, val)) {
            (Json::Array(kv), _) if kv.len() == 2 => (read(&kv[0], key, &at.item(0))?, read(&kv[1], val, &at.item(1))?),
            (Json::Object(_), Some(field)) => {
                let d = read(x, val, &at)?;
                (d.field(field).cloned().ok_or_else(|| at.unfit("not an entry"))?, d)
            }
            _ => return Err(at.unfit("not an entry")),
        });
    }
    if let Some(i) = again(out.iter().map(|(k, _)| k), key).filter(|_| from.is_asked) {
        return Err(from.item(i).unfit("a key twice"));
    }
    Ok(Data::Map(out))
}

/// The place of the first that is there before it too, by how they are written.
fn again<'d>(mut all: impl Iterator<Item = &'d Data>, ty: &'static Ty) -> Option<usize> {
    let mut seen = HashSet::new();
    all.position(|d| {
        let mut out = String::new();
        encode_whole(&mut out, d, ty);
        !seen.insert(out)
    })
}

/// Whether a value of the type can be `null`, so that `Some` of it has to say that it is there.
fn nullable(ty: &Ty) -> bool {
    matches!(ty.shape, Shape::Option(_) | Shape::Unit)
}

const SOME: &str = "some";

/// The field of a map's record values that can hold their key: the first, when it is of the key's type.
fn key_field(key: &'static Ty, value: &'static Ty) -> Option<&'static str> {
    match &value.shape {
        Shape::Record([(name, t), ..]) if std::ptr::eq(*t, key) => Some(name),
        _ => None,
    }
}

/// A value too large for the store, or too deep.
#[derive(Debug)]
pub struct Full;

/// Whether the reader comes to the end of a document.
pub fn is_readable(document: &str) -> bool {
    let (mut depth, mut text, mut escaped) = (0, false, false);
    document.bytes().all(|b| {
        match b {
            _ if escaped => escaped = false,
            b'\\' => escaped = true,
            b'"' => text = !text,
            b'[' | b'{' if !text => depth += 1,
            b']' | b'}' if !text => depth -= 1,
            _ => {}
        }
        depth <= MAX_DEPTH
    })
}

/// Writes `d`, a value of `ty`, canonically.
pub fn encode(out: &mut String, d: &Data, ty: &'static Ty) -> Result<(), Full> {
    write(out, d, ty, LIMIT)
}

/// The same with all digits of every `Int`, for an answer: a store takes none that a reader of JSON may round.
pub fn encode_whole(out: &mut String, d: &Data, ty: &'static Ty) {
    // No `Int` is beyond its own limit.
    let _ = write(out, d, ty, Int::MAX);
}

fn write(out: &mut String, d: &Data, ty: &'static Ty, limit: Int) -> Result<(), Full> {
    match (&ty.shape, d) {
        (_, Data::Unit | Data::None) => out.push_str("null"),
        (_, Data::Bool(b)) => out.push_str(if *b { "true" } else { "false" }),
        (_, Data::Int(n)) => {
            if *n > limit || *n < -limit {
                return Err(Full);
            }
            out.push_str(&n.to_string());
        }
        (_, Data::Text(t)) => text(out, t),
        // Its nanoseconds have more digits than most readers of JSON keep of a number.
        (_, Data::Time(t)) => text(out, &t.to_string()),
        (Shape::Option(t), Data::Some(v)) if nullable(t) => object(out, &[(SOME, *t)], [&**v], limit)?,
        (Shape::Option(t), Data::Some(v)) => write(out, v, t, limit)?,
        (Shape::List(t) | Shape::Set(t), Data::List(xs) | Data::Set(xs)) => {
            array(out, xs.iter(), |out, x| write(out, x, t, limit))?
        }
        (Shape::Tuple(ts), Data::Tuple(xs)) => array(out, ts.iter().zip(xs), |out, (t, x)| write(out, x, t, limit))?,
        (Shape::Map(k, v), Data::Map(entries)) => {
            let holds = |f: &str| entries.iter().all(|(kx, vx)| vx.field(f) == Some(kx));
            if key_field(k, v).is_some_and(holds) {
                array(out, entries.iter(), |out, (_, x)| write(out, x, v, limit))?;
            } else {
                array(out, entries.iter(), |out, (kx, vx)| {
                    array(out, [(kx, k), (vx, v)].into_iter(), |out, (x, t)| write(out, x, t, limit))
                })?;
            }
        }
        (Shape::Journal(of), Data::Map(entries)) => {
            array(out, entries.iter(), |out, (step, entry)| journal::encode(out, step, entry, of))?;
        }
        (Shape::Record(fields), Data::Record(values)) => object(out, fields, values.iter().map(|(_, v)| v), limit)?,
        (Shape::Sum(variants), Data::Variant(name, values)) => {
            let fields = variants.iter().find(|(n, _)| n == name).map_or(&[][..], |(_, f)| *f);
            if values.is_empty() {
                text(out, name);
            } else {
                out.push('{');
                text(out, name);
                out.push(':');
                object(out, fields, values.iter().map(|(_, v)| v), limit)?;
                out.push('}');
            }
        }
        _ => out.push_str("null"),
    }
    Ok(())
}

/// Writes these values under their fields' names.
pub fn object<'a>(
    out: &mut String,
    fields: &[(&str, &'static Ty)],
    values: impl IntoIterator<Item = &'a Data>,
    limit: Int,
) -> Result<(), Full> {
    out.push('{');
    for (i, ((name, t), v)) in fields.iter().zip(values).enumerate() {
        if i > 0 {
            out.push(',');
        }
        text(out, name);
        out.push(':');
        write(out, v, t, limit)?;
    }
    out.push('}');
    Ok(())
}

pub fn array<T>(
    out: &mut String,
    items: impl Iterator<Item = T>,
    mut each: impl FnMut(&mut String, T) -> Result<(), Full>,
) -> Result<(), Full> {
    out.push('[');
    for (i, x) in items.enumerate() {
        if i > 0 {
            out.push(',');
        }
        each(out, x)?;
    }
    out.push(']');
    Ok(())
}

/// A string: `"`, `\` and control characters escaped, `\u000a`, everything else raw UTF-8.
pub fn text(out: &mut String, t: &str) {
    out.push('"');
    for c in t.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            '\0'..='\u{1f}' => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            _ => out.push(c),
        }
    }
    out.push('"');
}
