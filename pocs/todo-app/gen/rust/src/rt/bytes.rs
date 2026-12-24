//! `Bytes`: a value of its own beside `Text` and `List`. Ordered byte by byte, a prefix first.

use super::int::count;
use super::text::width;
use super::{Int, R, Show, fail, missing, stop};

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Bytes(pub Vec<u8>);

pub fn size(b: &Bytes) -> Int {
    count(b.0.len())
}

/// The byte at `i`; outside fails `Missing`.
pub fn at(b: &Bytes, i: Int) -> R<Int> {
    usize::try_from(i).ok().and_then(|i| b.0.get(i)).map(|x| Int::from(*x)).ok_or_else(missing)
}

pub fn take(b: &Bytes, n: Int) -> Bytes {
    Bytes(b.0.iter().take(width(n)).copied().collect())
}

pub fn drop(b: &Bytes, n: Int) -> Bytes {
    Bytes(b.0.iter().skip(width(n)).copied().collect())
}

pub fn concat(a: &Bytes, b: &Bytes) -> Bytes {
    Bytes([a.0.as_slice(), &b.0].concat())
}

/// The UTF-8 of a text.
pub fn of_text(t: &str) -> Bytes {
    Bytes(t.as_bytes().to_vec())
}

/// Strict UTF-8; anything else fails `NotText`.
pub fn text(b: &Bytes) -> R<String> {
    String::from_utf8(b.0.clone()).map_err(|_| fail("NotText", Vec::new()))
}

pub fn list(b: &Bytes) -> Vec<Int> {
    b.0.iter().map(|x| Int::from(*x)).collect()
}

/// The same as `u8`s.
pub fn words(b: &Bytes) -> Vec<u8> {
    b.0.clone()
}

/// An item that is no byte stops `E-CLAIM`.
pub fn of_list(xs: &[Int]) -> R<Bytes> {
    let byte = |x: &Int| u8::try_from(*x).map_err(|_| stop("E-CLAIM", "an item that is no byte"));
    xs.iter().map(byte).collect::<R<_>>().map(Bytes)
}

/// The low `8 * count` bits of `n`, two's complement.
pub fn of_int(n: Int, count: usize, little: bool) -> Bytes {
    let lowest_first = n.to_le_bytes();
    // Past the number itself there is only its sign.
    let sign = if n < 0 { 0xff } else { 0 };
    let mut bytes: Vec<u8> = (0..count).map(|i| lowest_first.get(i).copied().unwrap_or(sign)).collect();
    if !little {
        bytes.reverse();
    }
    Bytes(bytes)
}

/// The number these at most eight bytes are.
pub fn int(b: &Bytes, little: bool, signed: bool) -> Int {
    let add = |n: Int, x: &u8| (n << 8) | Int::from(*x);
    let n = if little { b.0.iter().rev().fold(0, add) } else { b.0.iter().fold(0, add) };
    let bits = 8 * b.0.len();
    if signed && bits > 0 && n >> (bits - 1) == 1 { n - (1 << bits) } else { n }
}

/// `b"ab\x00"`: ASCII that prints as it is, `\" \\ \n \t`, any other byte `\xNN`.
impl Show for Bytes {
    fn show(&self) -> String {
        let mut out = String::from("b\"");
        for x in &self.0 {
            match x {
                b'"' => out.push_str("\\\""),
                b'\\' => out.push_str("\\\\"),
                b'\n' => out.push_str("\\n"),
                b'\t' => out.push_str("\\t"),
                b' '..=b'~' => out.push(char::from(*x)),
                _ => out.push_str(&format!("\\x{x:02x}")),
            }
        }
        out.push('"');
        out
    }
}
