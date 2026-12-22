//! `int.*` but for the bits of a word.

use super::{no_fit, overflow};
use crate::eval::machine::{Halt, Halted, Machine, mismatch};
use crate::eval::value::Value;
use crate::prim::Prim;
use spec_lang_diag::Diag;
use spec_lang_syntax::Span;

impl<'l> Machine<'l> {
    pub(super) fn int(&mut self, op: Prim, a: &[Value<'l>], span: Span) -> Halted<'l, Value<'l>> {
        use Value as V;
        if a.iter().any(|x| matches!(x, V::Time(_))) {
            // A sum of times is a time, and so is a time some number of times.
            let plain: Vec<V<'l>> = a.iter().map(|x| if let V::Time(n) = x { V::Int(*n) } else { x.clone() }).collect();
            return Ok(match self.int(op, &plain, span)? {
                V::Int(n) => V::Time(n),
                other => other,
            });
        }
        let int = |r: Option<i128>| r.map(V::Int).ok_or_else(|| overflow(span));
        Ok(match (op, a) {
            (Prim::IntAdd, [V::Int(x), V::Int(y)]) => int(x.checked_add(*y))?,
            (Prim::IntSub, [V::Int(x), V::Int(y)]) => int(x.checked_sub(*y))?,
            (Prim::IntMul, [V::Int(x), V::Int(y)]) => int(x.checked_mul(*y))?,
            (Prim::IntNeg, [V::Int(x)]) => int(x.checked_neg())?,
            (Prim::IntMod, [V::Int(_), V::Int(0)]) => return Err(Halt::fail("DivByZero")),
            (Prim::IntMod, [V::Int(x), V::Int(y)]) => {
                int(x.checked_rem_euclid(*y).map(|m| if *y < 0 && m != 0 { m + y } else { m }))?
            }
            (Prim::IntPow, [V::Int(x), V::Int(y)]) if *y >= 0 => {
                int(u32::try_from(*y).ok().and_then(|e| x.checked_pow(e)))?
            }
            (Prim::IntDiv, [V::Int(_), V::Int(_)]) => {
                return Err(Diag::error("E-OPEN", span, "`/` on Int is an open choice: say how to round")
                    .with_alternative("rounds down", Vec::new())
                    .with_alternative("truncates toward zero", Vec::new())
                    .with_note("write `a.div(b, floor)` or `a.div(b, trunc)`")
                    .into());
            }
            (Prim::IntBand | Prim::IntBor | Prim::IntBxor | Prim::IntShl | Prim::IntShr, [V::Int(x), V::Int(y)])
                if *x >= 0 && *y >= 0 =>
            {
                match op {
                    Prim::IntBand => V::Int(x & y),
                    Prim::IntBor => V::Int(x | y),
                    Prim::IntBxor => V::Int(x ^ y),
                    Prim::IntShl => {
                        int(u32::try_from(*y).ok().and_then(|s| x.checked_shl(s)).filter(|v| v >> y == *x))?
                    }
                    _ => V::Int(u32::try_from(*y).ok().and_then(|s| x.checked_shr(s)).unwrap_or(0)),
                }
            }
            (Prim::IntLt, [V::Int(x), V::Int(y)]) => V::Bool(x < y),
            (Prim::IntLe, [V::Int(x), V::Int(y)]) => V::Bool(x <= y),
            (Prim::IntGt, [V::Int(x), V::Int(y)]) => V::Bool(x > y),
            (Prim::IntGe, [V::Int(x), V::Int(y)]) => V::Bool(x >= y),
            (Prim::IntAbs, [V::Int(x)]) => {
                x.checked_abs().map(V::Int).ok_or_else(|| mismatch(span, "no `abs` of this Int"))?
            }
            (Prim::IntMin, [V::Int(x), V::Int(y)]) => V::Int(*x.min(y)),
            (Prim::IntMax, [V::Int(x), V::Int(y)]) => V::Int(*x.max(y)),
            (Prim::IntClamp, [V::Int(x), V::Int(lo), V::Int(hi)]) if lo <= hi => V::Int((*x).clamp(*lo, *hi)),
            _ => return Err(no_fit(op, span)),
        })
    }
}
