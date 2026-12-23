//! `Bytes`: any number of them, in order, and the numbers they hold (`docs/idea/28-standard-library.md`).

use super::Args;
use crate::error::{Halt, Halted};
use crate::value::Value;
use spec_lang_ir::num::Word;

pub(super) fn bytes_prop(b: &[u8], name: &str) -> Option<Value> {
    match name {
        "size" => Some(Value::Int(b.len() as i128)),
        "list" => Some(Value::list(b.iter().map(|x| Value::Word(Word::U8, (*x).into())).collect())),
        _ => None,
    }
}

pub(super) fn bytes_method(b: &[u8], name: &str, args: &Args) -> Halted<Option<Value>> {
    let at = |n: i128| usize::try_from(n.max(0)).map_or(b.len(), |n| n.min(b.len()));
    Ok(match (name, args.as_slice()) {
        ("take", [Some(Value::Int(n))]) => Some(Value::Bytes(b[..at(*n)].into())),
        ("drop", [Some(Value::Int(n))]) => Some(Value::Bytes(b[at(*n)..].into())),
        ("text", []) => Some(Value::text(std::str::from_utf8(b).map_err(|_| Halt::fail("NotText"))?)),
        _ => None,
    })
}

/// `x.to_bytes(e)`: as many bytes as the word has, two's complement.
pub(crate) fn bytes_of(w: Word, n: i128, little: bool) -> Vec<u8> {
    let mut bytes = n.to_le_bytes()[..w.bits() as usize / 8].to_vec();
    if !little {
        bytes.reverse();
    }
    bytes
}

/// `u32.of_bytes(b, e)`. `None`: there are not as many bytes as the word has.
pub(crate) fn word_of(w: Word, b: &[u8], little: bool) -> Option<i128> {
    if b.len() != w.bits() as usize / 8 {
        return None;
    }
    let join = |n: i128, x: &u8| n << 8 | i128::from(*x);
    let bits = if little { b.iter().rev().fold(0, join) } else { b.iter().fold(0, join) };
    Some(w.wrap(bits))
}
