//! What each primitive can do by itself, its arguments' own effects aside (`README.md`, Primitives). A literal argument
//! that rules an end out is taken into account: `n mod 10` never fails.

use super::Effects;
use crate::node::{Expr, ExprKind};
use crate::prim::Prim;

/// The most numbers `range.list` lists.
const RANGE_LIMIT: i128 = 10_000_000;

/// `receiver` is the first argument, absent when it is a place or the left side of a comparison; `rest` the others.
pub(super) fn effects(op: Prim, receiver: Option<&Expr>, rest: &[Expr]) -> Effects {
    let int = |i: usize| rest.get(i).and_then(literal);
    let mut fx = Effects::default();
    match op {
        Prim::Eq
        | Prim::Ne
        | Prim::Not
        | Prim::IntLt
        | Prim::IntLe
        | Prim::IntGt
        | Prim::IntGe
        | Prim::IntMin
        | Prim::IntMax
        | Prim::TextLt
        | Prim::TextLe
        | Prim::TextGt
        | Prim::TextGe
        | Prim::TextSize
        | Prim::TextStartsWith
        | Prim::TextContains
        | Prim::ListSize
        | Prim::ListGet
        | Prim::ListFold
        | Prim::ListAll
        | Prim::ListAny
        | Prim::ListFind
        | Prim::ListPosition
        | Prim::ListContains
        | Prim::SetSize
        | Prim::SetContains
        | Prim::MapSize
        | Prim::MapGet
        | Prim::MapHas
        | Prim::RangeHas
        | Prim::TraceSteps
        | Prim::TraceStates
        | Prim::StepEvent
        | Prim::StepReply
        | Prim::StepBefore
        | Prim::StepAfter => {}

        Prim::IntAdd
        | Prim::IntSub
        | Prim::IntMul
        | Prim::IntPow
        | Prim::IntDiv
        | Prim::IntBand
        | Prim::IntBor
        | Prim::IntBxor
        | Prim::IntShl
        | Prim::IntShr
        | Prim::IntAbs
        | Prim::ListSum
        | Prim::ListSumBy => fx.stops = true,
        Prim::IntNeg => fx.stops = receiver.and_then(literal).is_none(),
        Prim::IntMod => match int(0) {
            // The least Int by -1 leaves the range.
            Some(-1) => fx.stops = true,
            Some(0) => fx.fail("DivByZero"),
            Some(_) => {}
            None => {
                fx.fail("DivByZero");
                fx.stops = true;
            }
        },
        Prim::IntClamp => fx.stops = !matches!((int(0), int(1)), (Some(lo), Some(hi)) if lo <= hi),

        Prim::TextBytes
        | Prim::TextTrim
        | Prim::TextLower
        | Prim::TextTake
        | Prim::TextDrop
        | Prim::ListFilter
        | Prim::ListMap
        | Prim::ListFlatMap
        | Prim::ListDistinct
        | Prim::ListSort
        | Prim::ListSortBy
        | Prim::ListReversed
        | Prim::ListGroupBy
        | Prim::ListJoin
        | Prim::ListConcat
        | Prim::ListPush
        | Prim::SetList
        | Prim::SetOfList
        | Prim::SetUnion
        | Prim::SetDifference
        | Prim::SetInsert
        | Prim::SetRemove
        | Prim::MapKeys
        | Prim::MapValues
        | Prim::MapEntries
        | Prim::MapRemove => fx.allocates = true,

        Prim::TextSplit | Prim::TextReplace => {
            fx.allocates = true;
            fx.stops = !matches!(rest.first().map(|e| &e.kind), Some(ExprKind::Text(t)) if !t.is_empty());
        }
        Prim::ListTake | Prim::ListDrop => {
            fx.allocates = true;
            fx.stops = !int(0).is_some_and(|n| n >= 0);
        }
        Prim::RangeSize => fx.stops = !receiver.is_some_and(is_short),
        Prim::RangeList => {
            fx.allocates = true;
            fx.stops = !receiver.is_some_and(is_short);
        }

        Prim::ListFirst
        | Prim::ListLast
        | Prim::ListIndex
        | Prim::ListMin
        | Prim::ListMax
        | Prim::ListMinBy
        | Prim::ListMaxBy
        | Prim::MapIndex => fx.fail("Missing"),
        Prim::ListInsert | Prim::ListRemove => {
            fx.allocates = true;
            fx.fail("Missing");
        }
        Prim::ListZip => {
            fx.allocates = true;
            fx.fail("Uneven");
        }

        Prim::IntWrap
        | Prim::IntWrapMul
        | Prim::IntTrailingZeros
        | Prim::IntLeadingZeros
        | Prim::IntCountOnes
        | Prim::ExactOf
        | Prim::ExactMin
        | Prim::ExactMax
        | Prim::ExactLt
        | Prim::ExactLe
        | Prim::ExactGt
        | Prim::ExactGe
        | Prim::FloatRatio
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
        | Prim::FloatSum
        | Prim::TextMatches
        | Prim::BytesSize
        | Prim::DateYear
        | Prim::DateMonth
        | Prim::DateDay
        | Prim::DateWeekday
        | Prim::UrlPort
        | Prim::BytesInt
        | Prim::BytesLt
        | Prim::BytesLe
        | Prim::BytesGt
        | Prim::BytesGe
        | Prim::RangeHasOf
        | Prim::StepAt
        | Prim::WorldAt
        | Prim::ArrayFill
        | Prim::AtomicNew
        | Prim::AtomicValue
        | Prim::AtomicLoad
        | Prim::AtomicStore
        | Prim::AtomicAdd => {}
        Prim::AtomicReplaceIf => fx.fail("Changed"),
        Prim::IntWrapPow
        | Prim::IntWrapShl
        | Prim::IntWrapShr
        | Prim::ExactClamp
        | Prim::FloatClamp
        | Prim::ExactAdd
        | Prim::ExactSub
        | Prim::ExactMul
        | Prim::ExactPow
        | Prim::ExactNeg
        | Prim::ExactAbs
        | Prim::ExactRound
        | Prim::ExactSum
        | Prim::FloatPow
        | Prim::ArrayIndex => fx.stops = true,
        Prim::IntDivRound | Prim::ExactDiv => {
            if int(0).is_none_or(|by| by == 0) {
                fx.fail("DivByZero");
            }
            fx.stops = true;
        }
        Prim::IntSplit => {
            if int(0).is_none_or(|by| by == 0) {
                fx.fail("DivByZero");
            }
            (fx.stops, fx.allocates) = (true, true);
        }
        Prim::FloatRound | Prim::FloatExact => {
            fx.fail("NotFinite");
            fx.stops = true;
        }
        Prim::BytesIndex | Prim::DataField => fx.fail("Missing"),
        Prim::BytesText => {
            fx.allocates = true;
            fx.fail("NotText");
        }
        Prim::BytesOfList => {
            fx.allocates = true;
            fx.stops = true;
        }
        Prim::BytesTake
        | Prim::BytesDrop
        | Prim::BytesConcat
        | Prim::BytesList
        | Prim::BytesOfInt
        | Prim::UrlScheme
        | Prim::UrlHost
        | Prim::UrlPath
        | Prim::UrlQuery
        | Prim::UrlFragment
        | Prim::ArrayList => fx.allocates = true,
    }
    fx
}

/// The number a literal is, a negative one included.
fn literal(e: &Expr) -> Option<i128> {
    match &e.kind {
        ExprKind::Int(n) => Some(*n),
        ExprKind::Prim { op: Prim::IntNeg, args, .. } => match args.as_slice() {
            [Expr { kind: ExprKind::Int(n), .. }] => n.checked_neg(),
            _ => None,
        },
        _ => None,
    }
}

/// A range between two literals that `range.list` lists, and `range.size` counts.
fn is_short(e: &Expr) -> bool {
    let ExprKind::Range { lo, hi, .. } = &e.kind else { return false };
    matches!((literal(lo), literal(hi)), (Some(lo), Some(hi)) if hi.saturating_sub(lo) <= RANGE_LIMIT)
}
