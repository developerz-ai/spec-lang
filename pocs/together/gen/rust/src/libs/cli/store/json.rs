//! The store's bytes: strict JSON read into a tree, then into plain data by the states' declared types; and the
//! canonical writer. What each type is written as says `libs/cli/real/README.md`, for every language.

use crate::rt::Int;
use crate::rt::data::{Data, Shape, Ty};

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

struct Reader<'a> {
    text: &'a [u8],
    at: usize,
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
                if self.eat(b'}') {
                    return Some(Json::Object(members));
                }
                loop {
                    self.white();
                    let key = self.string()?;
                    if members.iter().any(|(k, _)| *k == key) || !self.eat(b':') {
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
pub fn parse(bytes: &[u8]) -> Option<Json> {
    let mut r = Reader { text: bytes, at: 0 };
    let v = r.value(0)?;
    r.white();
    (r.at == bytes.len()).then_some(v)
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

fn int(literal: &str) -> Option<Int> {
    // With a fraction or an exponent it does not parse.
    let n: Int = literal.parse().ok()?;
    (n.abs() <= LIMIT).then_some(n)
}

/// The value of `ty` that it is written as.
pub fn decode(v: &Json, ty: &'static Ty) -> Option<Data> {
    let d = match (&ty.shape, v) {
        (Shape::Unit, Json::Null) => Data::Unit,
        (Shape::Bool, Json::Bool(b)) => Data::Bool(*b),
        (Shape::Int, Json::Number(n)) => Data::Int(int(n)?),
        (Shape::Text, Json::Text(t)) => Data::Text(t.clone()),
        (Shape::Time(_), Json::Text(t)) => Data::Time(whole(t)?),
        (Shape::Option(_), Json::Null) => Data::None,
        (Shape::Option(t), Json::Object(members)) if nullable(t) => match members.as_slice() {
            [(some, v)] if some == SOME => Data::Some(Box::new(decode(v, t)?)),
            _ => return None,
        },
        (Shape::Option(t), v) if !nullable(t) => Data::Some(Box::new(decode(v, t)?)),
        (Shape::List(t), Json::Array(xs)) => Data::List(xs.iter().map(|x| decode(x, t)).collect::<Option<_>>()?),
        (Shape::Set(t), Json::Array(xs)) => Data::Set(xs.iter().map(|x| decode(x, t)).collect::<Option<_>>()?),
        (Shape::Tuple(ts), Json::Array(xs)) if ts.len() == xs.len() => {
            Data::Tuple(ts.iter().zip(xs).map(|(t, x)| decode(x, t)).collect::<Option<_>>()?)
        }
        (Shape::Map(k, val), Json::Array(xs)) => {
            let entry = |x: &Json| match x {
                Json::Array(kv) if kv.len() == 2 => Some((decode(&kv[0], k)?, decode(&kv[1], val)?)),
                Json::Object(_) => {
                    let d = decode(x, val)?;
                    Some((d.field(key_field(k, val)?)?.clone(), d))
                }
                _ => None,
            };
            Data::Map(xs.iter().map(entry).collect::<Option<_>>()?)
        }
        (Shape::Record(fields), Json::Object(members)) => {
            if members.len() != fields.len() {
                return None;
            }
            let mut out = Vec::new();
            for (name, t) in *fields {
                let (_, x) = members.iter().find(|(k, _)| k == name)?;
                out.push((*name, decode(x, t)?));
            }
            Data::Record(out)
        }
        (Shape::Sum(variants), Json::Text(name)) => {
            let (n, fields) = variants.iter().find(|(n, _)| n == name)?;
            if !fields.is_empty() {
                return None;
            }
            Data::Variant(n, Vec::new())
        }
        (Shape::Sum(variants), Json::Object(members)) if members.len() == 1 => {
            let (name, Json::Object(inner)) = &members[0] else { return None };
            let (n, fields) = variants.iter().find(|(n, _)| n == name)?;
            if inner.len() != fields.len() || fields.is_empty() {
                return None;
            }
            let mut out = Vec::new();
            for (f, t) in *fields {
                let (_, x) = inner.iter().find(|(k, _)| k == f)?;
                out.push((*f, decode(x, t)?));
            }
            Data::Variant(n, out)
        }
        _ => return None,
    };
    Some(d)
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
    match (&ty.shape, d) {
        (_, Data::Unit | Data::None) => out.push_str("null"),
        (_, Data::Bool(b)) => out.push_str(if *b { "true" } else { "false" }),
        (_, Data::Int(n)) => {
            if n.abs() > LIMIT {
                return Err(Full);
            }
            out.push_str(&n.to_string());
        }
        (_, Data::Text(t)) => text(out, t),
        // Its nanoseconds have more digits than most readers of JSON keep of a number.
        (_, Data::Time(t)) => text(out, &t.to_string()),
        (Shape::Option(t), Data::Some(v)) if nullable(t) => object(out, &[(SOME, *t)], [&**v])?,
        (Shape::Option(t), Data::Some(v)) => encode(out, v, t)?,
        (Shape::List(t) | Shape::Set(t), Data::List(xs) | Data::Set(xs)) => {
            array(out, xs.iter(), |out, x| encode(out, x, t))?
        }
        (Shape::Tuple(ts), Data::Tuple(xs)) => array(out, ts.iter().zip(xs), |out, (t, x)| encode(out, x, t))?,
        (Shape::Map(k, v), Data::Map(entries)) => {
            let holds = |f: &str| entries.iter().all(|(kx, vx)| vx.field(f) == Some(kx));
            if key_field(k, v).is_some_and(holds) {
                array(out, entries.iter(), |out, (_, x)| encode(out, x, v))?;
            } else {
                array(out, entries.iter(), |out, (kx, vx)| {
                    array(out, [(kx, k), (vx, v)].into_iter(), |out, (x, t)| encode(out, x, t))
                })?;
            }
        }
        (Shape::Record(fields), Data::Record(values)) => object(out, fields, values.iter().map(|(_, v)| v))?,
        (Shape::Sum(variants), Data::Variant(name, values)) => {
            let fields = variants.iter().find(|(n, _)| n == name).map_or(&[][..], |(_, f)| *f);
            if values.is_empty() {
                text(out, name);
            } else {
                out.push('{');
                text(out, name);
                out.push(':');
                object(out, fields, values.iter().map(|(_, v)| v))?;
                out.push('}');
            }
        }
        _ => out.push_str("null"),
    }
    Ok(())
}

fn object<'a>(
    out: &mut String,
    fields: &[(&str, &'static Ty)],
    values: impl IntoIterator<Item = &'a Data>,
) -> Result<(), Full> {
    out.push('{');
    for (i, ((name, t), v)) in fields.iter().zip(values).enumerate() {
        if i > 0 {
            out.push(',');
        }
        text(out, name);
        out.push(':');
        encode(out, v, t)?;
    }
    out.push('}');
    Ok(())
}

fn array<T>(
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
