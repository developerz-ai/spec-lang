//! `exact.*` and `int.div_round`: decimals before somebody rounds them.

use super::{claim, no_fit, overflow};
use crate::eval::machine::{Halt, Halted, too_large};
use crate::eval::value::Value;
use crate::prim::Prim;
use spec_lang_ir::num::{ArithError, Num, Ratio, Rounding};
use spec_lang_syntax::Span;

/// What arithmetic without an answer is.
pub(super) fn halt<'l>(e: ArithError, span: Span) -> Halt<'l> {
    match e {
        ArithError::DivByZero => Halt::fail("DivByZero"),
        ArithError::NotFinite => Halt::fail("NotFinite"),
        ArithError::Inexact | ArithError::TooLarge => overflow(span),
    }
}

/// The rounding a variant of `core.Rounding` is.
pub(super) fn rounding(v: &Value<'_>) -> Option<Rounding> {
    if let Value::Variant(_, tag, _) = v { Rounding::of_tag(*tag) } else { None }
}

pub(super) fn apply<'l>(op: Prim, a: &[Value<'l>], span: Span) -> Halted<'l, Value<'l>> {
    use Value as V;
    let exact = |x: Result<Ratio, ArithError>| x.map(V::Exact).map_err(|e| halt(e, span));
    let int = |n: Result<i128, ArithError>| n.map(V::Int).map_err(|e| halt(e, span));
    match (op, a) {
        (Prim::IntDivRound, [V::Int(x), V::Int(y), how]) => {
            let how = rounding(how).ok_or_else(|| no_fit(op, span))?;
            int(how.div(*x, *y))
        }
        (Prim::IntSplit, [V::Int(_), V::Int(..0)]) => Err(claim(span, "a negative number of parts")),
        (Prim::IntSplit, [V::Int(_), V::Int(n)]) if *n > 10_000_000 => {
            Err(too_large(span, "more than ten million parts"))
        }
        (Prim::IntSplit, [V::Int(x), V::Int(n)]) => {
            let each = Rounding::Trunc.div(*x, *n).map_err(|e| halt(e, span))?;
            let left = x - each * n;
            Ok(V::list((0..*n).map(|i| V::Int(if i < left.abs() { each + left.signum() } else { each })).collect()))
        }
        (Prim::ExactOf, [V::Int(n), V::Int(scale)]) => {
            let scale = i32::try_from(*scale).map_err(|_| overflow(span))?;
            exact(Num { scale, ..Num::from(*n) }.ratio())
        }
        (Prim::ExactAdd, [V::Exact(x), V::Exact(y)]) => exact(x.add(*y)),
        (Prim::ExactSub, [V::Exact(x), V::Exact(y)]) => exact(x.sub(*y)),
        (Prim::ExactMul, [V::Exact(x), V::Exact(y)]) => exact(x.mul(*y)),
        (Prim::ExactDiv, [V::Exact(x), V::Exact(y)]) => exact(x.div(*y)),
        (Prim::ExactPow, [V::Exact(_), V::Int(n)]) if *n < 0 => Err(claim(span, "a negative exponent")),
        (Prim::ExactPow, [V::Exact(x), V::Int(n)]) => exact(x.pow(n.unsigned_abs())),
        (Prim::ExactNeg, [V::Exact(x)]) => exact(Ratio::ZERO.sub(*x)),
        (Prim::ExactAbs, [V::Exact(x)]) => exact(if *x < Ratio::ZERO { Ratio::ZERO.sub(*x) } else { Ok(*x) }),
        (Prim::ExactMin, [V::Exact(x), V::Exact(y)]) => Ok(V::Exact(*x.min(y))),
        (Prim::ExactMax, [V::Exact(x), V::Exact(y)]) => Ok(V::Exact(*x.max(y))),
        (Prim::ExactLt, [V::Exact(x), V::Exact(y)]) => Ok(V::Bool(x < y)),
        (Prim::ExactLe, [V::Exact(x), V::Exact(y)]) => Ok(V::Bool(x <= y)),
        (Prim::ExactGt, [V::Exact(x), V::Exact(y)]) => Ok(V::Bool(x > y)),
        (Prim::ExactGe, [V::Exact(x), V::Exact(y)]) => Ok(V::Bool(x >= y)),
        (Prim::ExactRound, [V::Exact(x), V::Int(scale), how]) => {
            let how = rounding(how).ok_or_else(|| no_fit(op, span))?;
            int(x.round(u32::try_from(*scale).map_err(|_| overflow(span))?, how))
        }
        (Prim::ExactClamp, [V::Exact(x), V::Exact(lo), V::Exact(hi)]) if lo <= hi => Ok(V::Exact(*x.clamp(lo, hi))),
        (Prim::ExactSum, [V::List(xs)]) => {
            let mut sum = Ratio::ZERO;
            for x in xs.iter() {
                let V::Exact(x) = x.bare() else { return Err(no_fit(op, span)) };
                sum = sum.add(x).map_err(|e| halt(e, span))?;
            }
            Ok(V::Exact(sum))
        }
        _ => Err(no_fit(op, span)),
    }
}
