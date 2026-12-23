//! The low bits of a number: words of a fixed width.

use super::{claim, no_fit};
use crate::eval::machine::Halted;
use crate::eval::value::Value;
use crate::prim::Prim;
use spec_lang_syntax::Span;

/// The low bits of a number of any size, two's complement.
#[derive(Clone, Copy)]
struct Width {
    bits: u32,
    signed: bool,
}

impl Width {
    fn of(bits: i128, signed: bool) -> Option<Width> {
        u32::try_from(bits).ok().filter(|bits| (1..=64).contains(bits)).map(|bits| Width { bits, signed })
    }

    fn low(self, n: i128) -> u64 {
        (n as u128 & (u128::MAX >> (128 - self.bits))) as u64
    }

    fn read(self, low: u64) -> i128 {
        let n = i128::from(low);
        if self.signed && n >> (self.bits - 1) == 1 { n - (1 << self.bits) } else { n }
    }
}

pub(super) fn apply<'l>(op: Prim, a: &[Value<'l>], span: Span) -> Halted<'l, Value<'l>> {
    use Value as V;
    let wide = |bits: &i128, signed: bool| Width::of(*bits, signed).ok_or_else(|| no_fit(op, span));
    Ok(V::Int(match (op, a) {
        (Prim::IntWrap, [V::Int(n), V::Int(bits), V::Bool(signed)]) => {
            let w = wide(bits, *signed)?;
            w.read(w.low(*n))
        }
        (Prim::IntWrapMul, [V::Int(x), V::Int(y), V::Int(bits), V::Bool(signed)]) => {
            let w = wide(bits, *signed)?;
            w.read(w.low(i128::from(w.low(*x).wrapping_mul(w.low(*y)))))
        }
        (Prim::IntWrapPow, [V::Int(_), V::Int(n), ..]) if *n < 0 => return Err(claim(span, "a negative exponent")),
        (Prim::IntWrapPow, [V::Int(x), V::Int(n), V::Int(bits), V::Bool(signed)]) => {
            let w = wide(bits, *signed)?;
            let (mut r, mut square, mut n) = (1u64, w.low(*x), *n);
            while n > 0 {
                if n % 2 == 1 {
                    r = r.wrapping_mul(square);
                }
                square = square.wrapping_mul(square);
                n /= 2;
            }
            w.read(w.low(i128::from(r)))
        }
        (Prim::IntWrapShl, [V::Int(x), V::Int(n), V::Int(bits), V::Bool(signed)]) if (0..*bits).contains(n) => {
            let w = wide(bits, *signed)?;
            w.read(w.low(i128::from(w.low(*x)) << n))
        }
        (Prim::IntWrapShr, [V::Int(x), V::Int(n), V::Int(bits)]) if (0..*bits).contains(n) => x >> n,
        (Prim::IntWrapShl | Prim::IntWrapShr, [V::Int(_), V::Int(_), V::Int(bits), ..]) => {
            return Err(claim(span, format!("a shift of {bits} bits by more or by less than none")));
        }
        (Prim::IntTrailingZeros, [V::Int(n), V::Int(bits)]) => {
            let w = wide(bits, false)?;
            i128::from(w.low(*n).trailing_zeros().min(w.bits))
        }
        (Prim::IntLeadingZeros, [V::Int(n), V::Int(bits)]) => {
            let w = wide(bits, false)?;
            i128::from(w.low(*n).leading_zeros() - (64 - w.bits))
        }
        (Prim::IntCountOnes, [V::Int(n), V::Int(bits)]) => i128::from(wide(bits, false)?.low(*n).count_ones()),
        _ => return Err(no_fit(op, span)),
    }))
}
