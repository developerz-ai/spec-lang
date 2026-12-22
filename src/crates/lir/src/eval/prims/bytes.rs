//! `bytes.*`.

use super::{claim, no_fit};
use crate::eval::machine::{Halt, Halted};
use crate::eval::value::Value;
use crate::prim::Prim;
use spec_lang_syntax::Span;

pub(super) fn apply<'l>(op: Prim, a: &[Value<'l>], span: Span) -> Halted<'l, Value<'l>> {
    use Value as V;
    // As many as there are, from 0.
    let count = |n: i128, of: &[u8]| usize::try_from(n.max(0)).unwrap_or(usize::MAX).min(of.len());
    Ok(match (op, a) {
        (Prim::BytesSize, [V::Bytes(b)]) => V::Int(b.len() as i128),
        (Prim::BytesIndex, [V::Bytes(b), V::Int(i)]) => {
            let byte = usize::try_from(*i).ok().and_then(|i| b.get(i));
            V::Int(i128::from(*byte.ok_or_else(|| Halt::fail("Missing"))?))
        }
        (Prim::BytesTake, [V::Bytes(b), V::Int(n)]) => V::Bytes(b[..count(*n, b)].into()),
        (Prim::BytesDrop, [V::Bytes(b), V::Int(n)]) => V::Bytes(b[count(*n, b)..].into()),
        (Prim::BytesConcat, [V::Bytes(x), V::Bytes(y)]) => V::Bytes([&**x, &**y].concat().into()),
        (Prim::BytesText, [V::Bytes(b)]) => V::text(std::str::from_utf8(b).map_err(|_| Halt::fail("NotText"))?),
        (Prim::BytesList, [V::Bytes(b)]) => V::list(b.iter().map(|b| V::Int(i128::from(*b))).collect()),
        (Prim::BytesOfList, [V::List(xs)]) => {
            let byte = |x: &V<'l>| match x {
                V::Int(n) => u8::try_from(*n).map_err(|_| claim(span, format!("{n} is no byte"))),
                _ => Err(no_fit(op, span)),
            };
            V::Bytes(xs.iter().map(byte).collect::<Halted<'l, Vec<u8>>>()?.into())
        }
        (Prim::BytesOfInt, [V::Int(n), V::Int(count), V::Bool(little)]) => {
            let count = usize::try_from(*count).map_err(|_| no_fit(op, span))?;
            // Past the 16 bytes of the number its sign goes on.
            let rest = if *n < 0 { 0xff } else { 0 };
            let mut out: Vec<u8> = n.to_le_bytes().into_iter().chain(std::iter::repeat(rest)).take(count).collect();
            if !little {
                out.reverse();
            }
            V::Bytes(out.into())
        }
        (Prim::BytesInt, [V::Bytes(b), ..]) if b.len() > 8 => {
            return Err(claim(span, format!("{} bytes are more than a number of 64 bits has", b.len())));
        }
        (Prim::BytesInt, [V::Bytes(b), V::Bool(little), V::Bool(signed)]) => {
            let push = |n: i128, b: &u8| n << 8 | i128::from(*b);
            let n = if *little { b.iter().rev().fold(0, push) } else { b.iter().fold(0, push) };
            let bits = 8 * b.len();
            V::Int(if *signed && bits > 0 && n >> (bits - 1) == 1 { n - (1 << bits) } else { n })
        }
        (Prim::BytesLt, [V::Bytes(x), V::Bytes(y)]) => V::Bool(x < y),
        (Prim::BytesLe, [V::Bytes(x), V::Bytes(y)]) => V::Bool(x <= y),
        (Prim::BytesGt, [V::Bytes(x), V::Bytes(y)]) => V::Bool(x > y),
        (Prim::BytesGe, [V::Bytes(x), V::Bytes(y)]) => V::Bool(x >= y),
        _ => return Err(no_fit(op, span)),
    })
}
