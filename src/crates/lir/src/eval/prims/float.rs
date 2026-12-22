//! `float.*`: binary64 with one NaN, the greatest number, and one zero.

use super::exact::{halt, rounding};
use super::{claim, no_fit};
use crate::eval::machine::{Halted, Machine};
use crate::eval::value::Value;
use crate::prim::Prim;
use spec_lang_ir::num::F64;
use spec_lang_syntax::Span;

pub(super) fn apply<'l>(op: Prim, a: &[Value<'l>], span: Span) -> Halted<'l, Value<'l>> {
    use Value as V;
    let float = |x: f64| V::Float(F64::new(x));
    Ok(match (op, a) {
        (Prim::FloatRatio, [V::Int(x), V::Int(y)]) => V::Float(F64::ratio(*x, *y)),
        (Prim::FloatAdd, [V::Float(x), V::Float(y)]) => float(x.get() + y.get()),
        (Prim::FloatSub, [V::Float(x), V::Float(y)]) => float(x.get() - y.get()),
        (Prim::FloatMul, [V::Float(x), V::Float(y)]) => float(x.get() * y.get()),
        (Prim::FloatDiv, [V::Float(x), V::Float(y)]) => float(x.get() / y.get()),
        (Prim::FloatNeg, [V::Float(x)]) => float(-x.get()),
        (Prim::FloatAbs, [V::Float(x)]) => float(x.get().abs()),
        (Prim::FloatSqrt, [V::Float(x)]) => float(x.get().sqrt()),
        (Prim::FloatMin, [V::Float(x), V::Float(y)]) => V::Float(*x.min(y)),
        (Prim::FloatMax, [V::Float(x), V::Float(y)]) => V::Float(*x.max(y)),
        (Prim::FloatLt, [V::Float(x), V::Float(y)]) => V::Bool(x < y),
        (Prim::FloatLe, [V::Float(x), V::Float(y)]) => V::Bool(x <= y),
        (Prim::FloatGt, [V::Float(x), V::Float(y)]) => V::Bool(x > y),
        (Prim::FloatGe, [V::Float(x), V::Float(y)]) => V::Bool(x >= y),
        (Prim::FloatRound, [V::Float(x), how]) => {
            let how = rounding(how).ok_or_else(|| no_fit(op, span))?;
            V::Int(x.round(how).map_err(|e| halt(e, span))?)
        }
        (Prim::FloatClamp, [V::Float(x), V::Float(lo), V::Float(hi)]) if lo <= hi => V::Float(*x.clamp(lo, hi)),
        (Prim::FloatExact, [V::Float(x)]) => V::Exact(x.exact().map_err(|e| halt(e, span))?),
        (Prim::FloatSum, [V::List(xs)]) => {
            let floats: Option<Vec<F64>> =
                xs.iter().map(|x| if let V::Float(x) = x.bare() { Some(x) } else { None }).collect();
            V::Float(F64::sum(&floats.ok_or_else(|| no_fit(op, span))?))
        }
        _ => return Err(no_fit(op, span)),
    })
}

impl<'l> Machine<'l> {
    /// `n` products, one after another, so the roundings are those of every other side.
    pub(super) fn float_power(&mut self, a: &[Value<'l>], span: Span) -> Halted<'l, Value<'l>> {
        let [Value::Float(x), Value::Int(n)] = a else { return Err(no_fit(Prim::FloatPow, span)) };
        if *n < 0 {
            return Err(claim(span, "a negative exponent"));
        }
        let mut power = F64::new(1.0);
        for _ in 0..*n {
            let next = F64::new(power.get() * x.get());
            // From here on no product changes it.
            if next == power {
                break;
            }
            self.tick(span)?;
            power = next;
        }
        Ok(Value::Float(power))
    }
}
