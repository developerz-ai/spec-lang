//! Every primitive, as `crate::prim` defines it: one file per family.

mod array;
mod atomic;
mod bits;
mod bytes;
mod exact;
mod float;
mod int;
mod list;
mod map;
mod set;
mod text;
mod url;

pub(crate) use array::item;

use super::machine::{Env, Halt, Halted, Machine, mismatch, runtime, too_large, too_long};
use super::value::Value;
use crate::node::Expr;
use crate::prim::Prim;
use crate::ty::LTy;
use spec_lang_diag::Diag;
use spec_lang_ir::Date;
use spec_lang_syntax::Span;

fn overflow<'l>(span: Span) -> Halt<'l> {
    runtime(
        span,
        "an Int beyond the evaluator's 128-bit range (the language's Int is unbounded; this evaluator is not)",
    )
}

/// The types are right, so it is what a value is that the primitive does not take.
fn takes<'l>(span: Span, p: Prim, want: &str) -> Halt<'l> {
    claim(span, format!("`{}` takes {want}", p.name()))
}

fn no_fit<'l>(op: Prim, span: Span) -> Halt<'l> {
    claim(span, format!("`{}` does not apply to these values", op.name()))
}

/// A claim that a number breaks.
fn claim<'l>(span: Span, what: impl Into<String>) -> Halt<'l> {
    Diag::error("E-CLAIM", span, what).into()
}

/// Whether `op` computes with numbers, whatever their type says of them.
fn is_arithmetic(op: Prim) -> bool {
    matches!(op, Prim::ListSum | Prim::ListSumBy | Prim::BytesIndex | Prim::BytesInt | Prim::BytesOfInt)
        || ["int.", "exact.", "float."].iter().any(|family| op.name().starts_with(family))
}

/// A primitive the evaluator does not have.
fn unsupported<'l>(op: Prim, span: Span) -> Halt<'l> {
    Diag::unsupported(span, format!("the primitive `{}`", op.name())).into()
}

impl<'l> Machine<'l> {
    pub(crate) fn prim(
        &mut self,
        env: &mut Env<'l>,
        op: Prim,
        args: &'l [Expr],
        ty: &LTy,
        span: Span,
    ) -> Halted<'l, Value<'l>> {
        let vals = self.eval_all(env, args)?;
        self.computed(op, vals, ty, span)
    }

    /// What `op` gives, as a `ty`: arithmetic knows the number alone, and an entry of a Map not which record it is.
    pub(crate) fn computed(&mut self, op: Prim, vals: Vec<Value<'l>>, ty: &LTy, span: Span) -> Halted<'l, Value<'l>> {
        if op == Prim::MapEntries {
            return map::entries(&vals, ty).ok_or_else(|| no_fit(op, span));
        }
        match (self.apply_prim(op, vals, span)?, ty) {
            (Value::List(parts), LTy::List(item)) if matches!(op, Prim::IntSplit | Prim::BytesList) => {
                let parts = parts.iter().map(|x| self.dressed(x.clone(), item, span));
                Ok(Value::list(parts.collect::<Halted<_>>()?))
            }
            (x, _) if is_arithmetic(op) => self.dressed(x, ty, span),
            (x, _) => Ok(x),
        }
    }

    fn holds(&mut self, f: &Value<'l>, x: Value<'l>, span: Span) -> Halted<'l, bool> {
        match self.apply(f, vec![x], span)? {
            Value::Bool(b) => Ok(b),
            _ => Err(mismatch(span, "a predicate gave no Bool")),
        }
    }

    /// What a primitive gives on these values.
    pub fn apply_prim(&mut self, op: Prim, a: Vec<Value<'l>>, span: Span) -> Halted<'l, Value<'l>> {
        let a = if is_arithmetic(op) { a.iter().map(Value::bare).collect() } else { a };
        let a = a.as_slice();
        match op {
            Prim::Eq
            | Prim::Ne
            | Prim::Not
            | Prim::RangeSize
            | Prim::RangeList
            | Prim::RangeHas
            | Prim::RangeHasOf
            | Prim::TraceSteps
            | Prim::TraceStates
            | Prim::StepEvent
            | Prim::StepReply
            | Prim::StepBefore
            | Prim::StepAfter
            | Prim::StepAt
            | Prim::WorldAt => self.general(op, a, span),
            Prim::IntAdd
            | Prim::IntSub
            | Prim::IntMul
            | Prim::IntNeg
            | Prim::IntMod
            | Prim::IntPow
            | Prim::IntDiv
            | Prim::IntBand
            | Prim::IntBor
            | Prim::IntBxor
            | Prim::IntShl
            | Prim::IntShr
            | Prim::IntLt
            | Prim::IntLe
            | Prim::IntGt
            | Prim::IntGe
            | Prim::IntAbs
            | Prim::IntMin
            | Prim::IntMax
            | Prim::IntClamp => self.int(op, a, span),
            Prim::TextLt
            | Prim::TextLe
            | Prim::TextGt
            | Prim::TextGe
            | Prim::TextSize
            | Prim::TextBytes
            | Prim::TextTrim
            | Prim::TextLower
            | Prim::TextStartsWith
            | Prim::TextContains
            | Prim::TextSplit
            | Prim::TextReplace
            | Prim::TextTake
            | Prim::TextDrop
            | Prim::TextMatches => self.text_prim(op, a, span),
            Prim::ListSize
            | Prim::ListFirst
            | Prim::ListLast
            | Prim::ListGet
            | Prim::ListIndex
            | Prim::ListFilter
            | Prim::ListMap
            | Prim::ListFlatMap
            | Prim::ListFold
            | Prim::ListAll
            | Prim::ListAny
            | Prim::ListFind
            | Prim::ListPosition
            | Prim::ListSum
            | Prim::ListSumBy
            | Prim::ListMin
            | Prim::ListMax
            | Prim::ListMinBy
            | Prim::ListMaxBy
            | Prim::ListContains
            | Prim::ListDistinct
            | Prim::ListSort
            | Prim::ListSortBy
            | Prim::ListReversed
            | Prim::ListTake
            | Prim::ListDrop
            | Prim::ListZip
            | Prim::ListGroupBy
            | Prim::ListJoin
            | Prim::ListConcat
            | Prim::ListPush
            | Prim::ListInsert
            | Prim::ListRemove => self.list_prim(op, a, span),
            Prim::SetList
            | Prim::SetOfList
            | Prim::SetSize
            | Prim::SetContains
            | Prim::SetUnion
            | Prim::SetDifference
            | Prim::SetInsert
            | Prim::SetRemove => self.set_prim(op, a, span),
            Prim::MapSize
            | Prim::MapKeys
            | Prim::MapValues
            | Prim::MapEntries
            | Prim::MapGet
            | Prim::MapIndex
            | Prim::MapHas
            | Prim::MapRemove => self.map_prim(op, a, span),
            Prim::IntWrap
            | Prim::IntWrapMul
            | Prim::IntWrapPow
            | Prim::IntTrailingZeros
            | Prim::IntLeadingZeros
            | Prim::IntCountOnes
            | Prim::IntWrapShl
            | Prim::IntWrapShr => bits::apply(op, a, span),
            Prim::IntDivRound
            | Prim::IntSplit
            | Prim::ExactOf
            | Prim::ExactAdd
            | Prim::ExactSub
            | Prim::ExactMul
            | Prim::ExactDiv
            | Prim::ExactPow
            | Prim::ExactNeg
            | Prim::ExactAbs
            | Prim::ExactMin
            | Prim::ExactMax
            | Prim::ExactLt
            | Prim::ExactLe
            | Prim::ExactGt
            | Prim::ExactGe
            | Prim::ExactRound
            | Prim::ExactClamp
            | Prim::ExactSum => exact::apply(op, a, span),
            Prim::FloatPow => self.float_power(a, span),
            Prim::FloatRatio
            | Prim::FloatAdd
            | Prim::FloatSub
            | Prim::FloatMul
            | Prim::FloatDiv
            | Prim::FloatNeg
            | Prim::FloatAbs
            | Prim::FloatSqrt
            | Prim::FloatMin
            | Prim::FloatMax
            | Prim::FloatLt
            | Prim::FloatLe
            | Prim::FloatGt
            | Prim::FloatGe
            | Prim::FloatRound
            | Prim::FloatClamp
            | Prim::FloatExact
            | Prim::FloatSum => float::apply(op, a, span),
            Prim::BytesSize
            | Prim::BytesIndex
            | Prim::BytesTake
            | Prim::BytesDrop
            | Prim::BytesConcat
            | Prim::BytesText
            | Prim::BytesList
            | Prim::BytesOfList
            | Prim::BytesOfInt
            | Prim::BytesInt
            | Prim::BytesLt
            | Prim::BytesLe
            | Prim::BytesGt
            | Prim::BytesGe => bytes::apply(op, a, span),
            Prim::DateYear | Prim::DateMonth | Prim::DateDay | Prim::DateWeekday => date(op, a, span),
            Prim::UrlScheme | Prim::UrlHost | Prim::UrlPort | Prim::UrlPath | Prim::UrlQuery | Prim::UrlFragment => {
                self.url(op, a, span)
            }
            Prim::ArrayIndex | Prim::ArrayFill | Prim::ArrayList => array::apply(op, a, span),
            Prim::AtomicNew
            | Prim::AtomicValue
            | Prim::AtomicLoad
            | Prim::AtomicStore
            | Prim::AtomicAdd
            | Prim::AtomicReplaceIf => atomic::apply(op, a, span),
            Prim::DataField => Err(unsupported(op, span)),
        }
    }

    /// Those that go for any type, and those of a range, a trace and a step.
    fn general(&mut self, op: Prim, a: &[Value<'l>], span: Span) -> Halted<'l, Value<'l>> {
        use Value as V;
        Ok(match (op, a) {
            (Prim::Eq, [x, y]) => V::Bool(x == y),
            (Prim::Ne, [x, y]) => V::Bool(x != y),
            (Prim::Not, [V::Bool(b)]) => V::Bool(!b),
            (Prim::RangeSize, [V::Range(of)]) if let Some((lo, hi)) = of.whole() => {
                if hi < lo {
                    return Ok(V::Int(0));
                }
                let size = hi.checked_sub(lo).and_then(|n| n.checked_add(of.inclusive.into()));
                V::Int(size.ok_or_else(|| overflow(span))?)
            }
            (Prim::RangeList, [V::Range(of)]) if let Some((lo, hi)) = of.whole() => {
                let far = hi.saturating_sub(lo).saturating_sub((!of.inclusive).into());
                if far > 10_000_000 {
                    return Err(too_large(span, "a range of more than ten million numbers"));
                }
                if !self.has_room(far) {
                    return Err(too_long(span));
                }
                if of.inclusive {
                    V::list((lo..=hi).map(V::Int).collect())
                } else {
                    V::list((lo..hi).map(V::Int).collect())
                }
            }
            (Prim::RangeHas | Prim::RangeHasOf, [V::Range(of), x]) => V::Bool(of.holds(x)),
            (Prim::TraceSteps, [V::Trace(t)]) => V::list(t.steps.clone()),
            (Prim::TraceStates, [V::Trace(t)]) => V::list(t.states.clone()),
            (Prim::StepEvent, [V::Step(s)]) => s.event.clone(),
            (Prim::StepReply, [V::Step(s)]) => s.reply.clone(),
            (Prim::StepBefore, [V::Step(s)]) => s.before.clone(),
            (Prim::StepAfter, [V::Step(s)]) => s.after.clone(),
            (Prim::StepAt, [V::Step(s)]) => V::Time(s.at),
            (Prim::WorldAt, [V::World(w)]) => V::Time(w.at),
            _ => return Err(no_fit(op, span)),
        })
    }
}

/// A part of a day of the calendar.
fn date<'l>(op: Prim, a: &[Value<'l>], span: Span) -> Halted<'l, Value<'l>> {
    let day = if let [Value::Date(days)] = a { Date::from_days(*days) } else { None };
    let day = day.ok_or_else(|| no_fit(op, span))?;
    let (year, month, of_month) = day.parts();
    let part = match op {
        Prim::DateYear => year,
        Prim::DateMonth => month,
        Prim::DateDay => of_month,
        _ => day.weekday(),
    };
    Ok(Value::Int(part.into()))
}
