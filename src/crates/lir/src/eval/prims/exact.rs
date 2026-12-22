//! `exact.*` and what rounds one: decimals before somebody rounds them.

use super::{no_fit, overflow, unsupported};
use crate::eval::machine::{Halt, Halted};
use crate::eval::value::Value;
use crate::prim::Prim;
use spec_lang_ir::num::Rounding;
use spec_lang_syntax::Span;

pub(super) fn apply<'l>(op: Prim, a: &[Value<'l>], span: Span) -> Halted<'l, Value<'l>> {
    match (op, a) {
        (Prim::IntDivRound, [Value::Time(x), Value::Time(y), how]) => {
            apply(op, &[Value::Int(*x), Value::Int(*y), how.clone()], span)
        }
        (Prim::IntDivRound, [Value::Int(_), Value::Int(0), _]) => Err(Halt::fail("DivByZero")),
        (Prim::IntDivRound, [Value::Int(x), Value::Int(y), Value::Variant(_, how, _)]) => {
            let how = Rounding::of_tag(*how).ok_or_else(|| no_fit(op, span))?;
            how.div(*x, *y).map(Value::Int).map_err(|_| overflow(span))
        }
        _ => Err(unsupported(op, span)),
    }
}
