//! The reader: RFC 8259, the whole of it, and nothing it does not allow.
//!
//! Three texts the grammar takes are refused, because no value stands for
//! them: an object that says one key twice, which has two readings; a `\u`
//! escape for half of a surrogate pair, which is no character; and more than
//! [`MAX_DEPTH`] levels.

use crate::{Json, Object};
use std::fmt;

/// Levels of arrays and objects a text may nest. The reader itself keeps its
/// open levels on the heap; what walks a value afterwards (printing, comparing,
/// dropping) recurses, and this bounds it.
pub const MAX_DEPTH: usize = 1000;

/// Why a text is not JSON, and where: the first byte that cannot stand there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JsonError {
    /// Bytes before the place.
    pub at: usize,
    /// Its line, and its column in characters, both from 1.
    pub line: usize,
    pub col: usize,
    /// `expected a value, found the end of the text`.
    pub what: String,
}

impl fmt::Display for JsonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}, column {}: {}", self.line, self.col, self.what)
    }
}

impl std::error::Error for JsonError {}

impl Json {
    /// The one value a text holds.
    pub fn parse(text: &str) -> Result<Json, JsonError> {
        let mut r = Reader { text, at: 0 };
        r.document().map_err(|what| {
            let before = text.get(..r.at).unwrap_or(text);
            let line_start = before.rfind('\n').map_or(0, |i| i + 1);
            JsonError {
                at: r.at,
                line: before.matches('\n').count() + 1,
                col: before[line_start..].chars().count() + 1,
                what,
            }
        })
    }
}

/// An array or an object whose end is still to come.
enum Open {
    Arr(Vec<Json>),
    Obj {
        members: Vec<(String, Json)>,
        /// Where the key of each member starts, and at last that of the value being read.
        keys: Vec<usize>,
        key: String,
    },
}

/// Reads from byte `at`, which stands at the culprit when a method fails.
struct Reader<'a> {
    text: &'a str,
    at: usize,
}

type Read<T> = Result<T, String>;

impl Reader<'_> {
    fn document(&mut self) -> Read<Json> {
        let mut open: Vec<Open> = Vec::new();
        loop {
            self.space();
            let value = match self.peek() {
                Some(b'[' | b'{') if open.len() == MAX_DEPTH => {
                    return Err(format!("more than {MAX_DEPTH} arrays and objects inside each other"));
                }
                Some(b'[') => {
                    self.at += 1;
                    self.space();
                    if !self.eat(b']') {
                        open.push(Open::Arr(Vec::new()));
                        continue;
                    }
                    Json::Arr(Vec::new())
                }
                Some(b'{') => {
                    self.at += 1;
                    self.space();
                    if !self.eat(b'}') {
                        let keys = vec![self.at];
                        let key = self.key("a key or `}`")?;
                        open.push(Open::Obj { members: Vec::new(), keys, key });
                        continue;
                    }
                    Json::Obj(Object::new())
                }
                _ => self.scalar()?,
            };
            if let Some(whole) = self.close(&mut open, value)? {
                return Ok(whole);
            }
        }
    }

    /// Put a value where it belongs, and end every array and object that ends
    /// after it. The whole document when nothing is left open; `None` when
    /// another value has to follow.
    fn close(&mut self, open: &mut Vec<Open>, mut value: Json) -> Read<Option<Json>> {
        loop {
            self.space();
            value = match open.pop() {
                None if self.at == self.text.len() => return Ok(Some(value)),
                None => return Err(self.expected("the end of the text")),
                Some(Open::Arr(mut items)) => {
                    items.push(value);
                    if self.eat(b',') {
                        open.push(Open::Arr(items));
                        return Ok(None);
                    }
                    if !self.eat(b']') {
                        return Err(self.expected("`,` or `]`"));
                    }
                    Json::Arr(items)
                }
                Some(Open::Obj { mut members, mut keys, key }) => {
                    members.push((key, value));
                    if self.eat(b',') {
                        self.space();
                        keys.push(self.at);
                        let key = self.key("a key")?;
                        open.push(Open::Obj { members, keys, key });
                        return Ok(None);
                    }
                    if !self.eat(b'}') {
                        return Err(self.expected("`,` or `}`"));
                    }
                    self.refuse_twice(&members, &keys)?;
                    Json::Obj(Object::of_distinct(members))
                }
            };
        }
    }

    /// The first key an object has said before is an error at that key.
    fn refuse_twice(&mut self, members: &[(String, Json)], keys: &[usize]) -> Read<()> {
        let mut sorted: Vec<(&str, usize)> =
            members.iter().map(|(k, _)| k.as_str()).zip(keys.iter().copied()).collect();
        sorted.sort_unstable();
        let twice = sorted.windows(2).filter(|w| w[0].0 == w[1].0).map(|w| w[1]).min_by_key(|(_, at)| *at);
        let Some((key, at)) = twice else { return Ok(()) };
        self.at = at;
        Err(format!("the key {} a second time in one object", Json::from(key)))
    }

    /// A key with its colon.
    fn key(&mut self, wanted: &str) -> Read<String> {
        if self.peek() != Some(b'"') {
            return Err(self.expected(wanted));
        }
        let key = self.string()?;
        self.space();
        if self.eat(b':') { Ok(key) } else { Err(self.expected("`:`")) }
    }

    fn scalar(&mut self) -> Read<Json> {
        match self.peek() {
            Some(b'"') => return self.string().map(Json::Str),
            Some(b'-' | b'0'..=b'9') => return self.number(),
            _ => {}
        }
        for (word, value) in [("null", Json::Null), ("true", Json::Bool(true)), ("false", Json::Bool(false))] {
            if self.rest().starts_with(word) {
                self.at += word.len();
                return Ok(value);
            }
        }
        Err(self.expected("a value"))
    }

    fn number(&mut self) -> Read<Json> {
        let rest = self.rest();
        match number_len(rest.as_bytes()) {
            Ok(len) => {
                let value = Json::of_number(&rest[..len]);
                self.at += len;
                Ok(value)
            }
            Err(len) => {
                self.at += len;
                Err(self.expected("a digit"))
            }
        }
    }

    fn string(&mut self) -> Read<String> {
        self.at += 1;
        let mut out = String::new();
        loop {
            let rest = self.rest();
            let plain = rest.bytes().position(|b| matches!(b, b'"' | b'\\' | 0..=0x1f)).unwrap_or(rest.len());
            out.push_str(&rest[..plain]);
            self.at += plain;
            match self.peek() {
                Some(b'"') => {
                    self.at += 1;
                    return Ok(out);
                }
                Some(b'\\') => out.push(self.escape()?),
                Some(_) => return Err(self.expected("an escape for a control character")),
                None => return Err(self.expected("`\"`")),
            }
        }
    }

    /// `\n`, `\u00e9`, or the two `\u` escapes of one character beyond 16 bits.
    fn escape(&mut self) -> Read<char> {
        self.at += 1;
        let plain = match self.peek() {
            Some(b @ (b'"' | b'\\' | b'/')) => char::from(b),
            Some(b'b') => '\u{8}',
            Some(b'f') => '\u{c}',
            Some(b'n') => '\n',
            Some(b'r') => '\r',
            Some(b't') => '\t',
            Some(b'u') => return self.unicode_escape(),
            _ => return Err(self.expected("an escape: one of \" \\ / b f n r t u")),
        };
        self.at += 1;
        Ok(plain)
    }

    fn unicode_escape(&mut self) -> Read<char> {
        let start = self.at - 1;
        self.at += 1;
        let first = self.hex4()?;
        let mut second = None;
        if (0xd800..0xdc00).contains(&first) && self.rest().starts_with("\\u") {
            self.at += 2;
            second = Some(self.hex4()?);
        }
        match char::decode_utf16([first].into_iter().chain(second)).next() {
            Some(Ok(c)) => Ok(c),
            _ => {
                self.at = start;
                Err("half of a surrogate pair is no character".to_string())
            }
        }
    }

    fn hex4(&mut self) -> Read<u16> {
        let mut code = 0;
        for _ in 0..4 {
            let digit = self.peek().and_then(|b| char::from(b).to_digit(16));
            let Some(digit) = digit.and_then(|d| u16::try_from(d).ok()) else {
                return Err(self.expected("a hexadecimal digit"));
            };
            code = code << 4 | digit;
            self.at += 1;
        }
        Ok(code)
    }

    fn space(&mut self) {
        while let Some(b' ' | b'\t' | b'\n' | b'\r') = self.peek() {
            self.at += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    fn eat(&mut self, byte: u8) -> bool {
        let found = self.peek() == Some(byte);
        self.at += usize::from(found);
        found
    }

    fn rest(&self) -> &str {
        self.text.get(self.at..).unwrap_or("")
    }

    fn expected(&self, wanted: &str) -> String {
        match self.rest().chars().next() {
            Some(c) if c.is_control() => format!("expected {wanted}, found U+{:04X}", u32::from(c)),
            Some(c) => format!("expected {wanted}, found `{c}`"),
            None => format!("expected {wanted}, found the end of the text"),
        }
    }
}

/// How many bytes at the start of `text` are a number; or, when they are none, how many
/// stand before the byte that should have been a digit.
///
/// `-?(0|[1-9][0-9]*)(\.[0-9]+)?([eE][+-]?[0-9]+)?`
pub(crate) fn number_len(text: &[u8]) -> Result<usize, usize> {
    let is = |at: usize, set: &[u8]| text.get(at).is_some_and(|b| set.contains(b));
    let digits = |at: usize| match text[at.min(text.len())..].iter().take_while(|b| b.is_ascii_digit()).count() {
        0 => Err(at),
        n => Ok(at + n),
    };
    let start = usize::from(is(0, b"-"));
    // What follows a leading zero is no part of the number.
    let mut end = if is(start, b"0") { start + 1 } else { digits(start)? };
    if is(end, b".") {
        end = digits(end + 1)?;
    }
    if is(end, b"eE") {
        end = digits(end + 1 + usize::from(is(end + 1, b"+-")))?;
    }
    Ok(end)
}
