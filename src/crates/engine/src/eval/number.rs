//! Numbers that are not whole numbers without a suffix, literals with a prefix, and what is called on a type of either
//! (`docs/idea/28-standard-library.md`).

use super::{Env, runtime};
use crate::error::{Halt, Halted};
use crate::interp::Interp;
use crate::value::{RangeValue, Value};
use spec_lang_diag::Diag;
use spec_lang_ir::num::{Dim, F64, Num, Suffix, Word};
use spec_lang_ir::{BinOp, Expr, Lit, OnType, UnOp};
use spec_lang_syntax::Span;
use std::cmp::Ordering;
use std::rc::Rc;

/// The length of so many nanoseconds, `None` where they are past 128 bits.
fn time(nanos: Option<i128>, span: Span) -> Halted<Value> {
    nanos.map(Value::Time).ok_or_else(|| runtime(span, "a Time beyond 128 bits of nanoseconds"))
}

impl Interp<'_> {
    /// `0.5`, `10ms`, `1u64`: a value of the type its suffix says.
    pub(super) fn number(&mut self, n: &Num, span: Span) -> Halted<Value> {
        match (&n.suffix, n.whole()) {
            (Suffix::Time(_), Ok(nanos)) => Ok(Value::Time(nanos)),
            _ => Err(Halt::unsupported(span, "a number that is not whole or has a suffix")),
        }
    }

    /// `(k)[m]`: the number `x` is, with a unit.
    pub(super) fn quantity(&mut self, _env: &mut Env, _x: &Expr, _unit: &Dim, span: Span) -> Halted<Value> {
        Err(Halt::unsupported(span, "a unit on a number"))
    }

    /// `-x`, `+x`.
    pub(super) fn signed(&mut self, op: UnOp, x: Value, span: Span) -> Halted<Value> {
        match (op, x) {
            (UnOp::Pos, x @ Value::Time(_)) => Ok(x),
            (UnOp::Neg, Value::Time(t)) => time(t.checked_neg(), span),
            _ => Err(Halt::unsupported(span, "the sign of a number that is no Int and no Time")),
        }
    }

    /// `a op b`, where one of them at least is no `Int`.
    pub(super) fn measures(&mut self, op: BinOp, a: Value, b: Value, span: Span) -> Halted<Value> {
        use Value::{Int, Time};
        match (op, &a, &b) {
            (BinOp::Add, Time(x), Time(y)) => time(x.checked_add(*y), span),
            (BinOp::Sub, Time(x), Time(y)) => time(x.checked_sub(*y), span),
            (BinOp::Mul, Int(x), Time(y)) | (BinOp::Mul, Time(x), Int(y)) => time(x.checked_mul(*y), span),
            (BinOp::Div, Time(x), Time(y)) => Ok(Value::Float(F64::ratio(*x, *y))),
            (BinOp::Div, Time(_), Int(_)) => {
                Err(Diag::error("E-OPEN", span, "a Time by an Int is an open choice: say how to round")
                    .with_note("write `t.div(n * 1ns, floor) * 1ns`, or another rounding")
                    .into())
            }
            (_, Time(_) | Int(_), Time(_) | Int(_)) => Err(self.does_not_apply(op, &a, &b, span)),
            _ => Err(Halt::unsupported(span, "arithmetic on numbers that are no Int and no Time")),
        }
    }

    /// How `a` stands to `b`, where one of them at least is no `Int`.
    pub(super) fn order(&mut self, a: &Value, b: &Value, span: Span) -> Halted<Ordering> {
        match (a, b) {
            (Value::Time(x), Value::Time(y)) => Ok(x.cmp(y)),
            (Value::Time(_), _) | (_, Value::Time(_)) => Err(self.not_one_kind(a, b, span)),
            _ => Err(Halt::unsupported(span, "`<` on numbers that are no Int and no Time")),
        }
    }

    /// `lo..=hi` over numbers that are no `Int`.
    pub(super) fn range(&mut self, lo: Value, hi: Value, inclusive: bool, span: Span) -> Halted<Value> {
        match (&lo, &hi) {
            (Value::Time(_), Value::Time(_)) => Ok(Value::Range(Rc::new(RangeValue { lo, hi, inclusive }))),
            _ => Err(Halt::unsupported(span, "a range over numbers that are no Int and no Time")),
        }
    }

    pub(super) fn literal(&mut self, _l: &Lit, span: Span) -> Halted<Value> {
        Err(Halt::unsupported(span, "a literal with a prefix"))
    }

    /// `x ± by`: from `x - by` to `x + by`, both included.
    pub(super) fn around(&mut self, _env: &mut Env, _x: &Expr, _by: &Expr, span: Span) -> Halted<Value> {
        Err(Halt::unsupported(span, "`±`"))
    }

    /// `u8(n)`: `n` fits, or the claim is broken.
    pub(super) fn word(&mut self, _w: Word, _args: Vec<Option<Value>>, span: Span) -> Halted<Value> {
        Err(Halt::unsupported(span, "a conversion to a machine word"))
    }

    /// `u8.wrap(n)`, `u32.of_bytes(b, e)`.
    pub(super) fn on_type(&mut self, _w: Word, _op: OnType, _args: Vec<Option<Value>>, span: Span) -> Halted<Value> {
        Err(Halt::unsupported(span, "a member called on a type"))
    }

    /// `Array(fill: x)`: `x` as often as the type says.
    pub(super) fn array_fill(&mut self, _env: &mut Env, _x: &Expr, span: Span) -> Halted<Value> {
        Err(Halt::unsupported(span, "`Array(fill: ..)`"))
    }
}
