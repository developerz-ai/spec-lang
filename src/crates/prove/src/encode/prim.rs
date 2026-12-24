//! The operations of the LIR, each once (`lir/README.md`, Primitives).

use super::{Encoder, Flow, Meaning, R, Sv, lost};
use crate::term::Terms;
use crate::value::{ground, quote, val, value};
use spec_lang_lir::node::Expr;
use spec_lang_lir::{LTy, Prim};
use spec_lang_proof::{Bank, TermId};
use spec_lang_syntax::Span;

impl<'l> Encoder<'l> {
    pub(super) fn prim(&mut self, fl: &mut Flow<'l>, op: Prim, args: &'l [Expr], e: &'l Expr) -> R<Sv<'l>> {
        let mut given = Vec::with_capacity(args.len());
        for a in args {
            given.push(self.expr(fl, a)?);
            if fl.live == Terms::FALSE {
                return Ok(Sv::Dead);
            }
        }
        let types: Vec<LTy> = args.iter().map(|a| a.ty.clone()).collect();
        self.apply_prim(fl, op, given, &types, &e.ty, e.span)
    }

    /// What `op` gives on these values of these types.
    pub(super) fn apply_prim(
        &mut self,
        fl: &mut Flow<'l>,
        op: Prim,
        args: Vec<Sv<'l>>,
        types: &[LTy],
        ty: &LTy,
        span: Span,
    ) -> R<Sv<'l>> {
        if fl.live == Terms::FALSE {
            return Ok(Sv::Dead);
        }
        // One step after the other, as the evaluator has them: an atomic place is what it holds.
        let same = match op {
            Prim::AtomicNew | Prim::AtomicValue | Prim::AtomicLoad => args.first(),
            Prim::AtomicStore => args.get(1),
            _ => None,
        };
        if let Some(same) = same {
            return Ok(same.clone());
        }
        if is_word(ty) {
            return lost(
                span,
                format!("`{}` that gives a machine word: one that is too large stops the run", op.name()),
            );
        }
        if let Some(of_trace) = self.of_trace(op, &args) {
            return of_trace;
        }
        if let (Prim::Eq | Prim::Ne, [a, b]) = (op, &args[..])
            && let Some(same) = self.same_keys(a, b)?
        {
            return Ok(Sv::T(if op == Prim::Eq { same } else { self.terms.not(same)? }));
        }
        match op {
            // Both are the sequence of the items.
            Prim::ArrayList => match args.into_iter().next() {
                Some(items) => Ok(items),
                None => lost(span, "an operation on too few values"),
            },
            Prim::Eq | Prim::Ne | Prim::Not => {
                let args = self.terms_of(&args)?;
                let r = match (op, &args[..]) {
                    (Prim::Eq, &[a, b]) => self.terms.eq(a, b)?,
                    (Prim::Ne, &[a, b]) => {
                        let same = self.terms.eq(a, b)?;
                        self.terms.not(same)?
                    }
                    (Prim::Not, &[a]) => self.terms.not(a)?,
                    _ => return lost(span, "an operation on too few values"),
                };
                Ok(Sv::T(r))
            }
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
            | Prim::IntClamp => {
                let args = self.terms_of(&args)?;
                self.number(fl, op, &args, types, ty, span).map(Sv::T)
            }
            Prim::TextSize
            | Prim::TextLt
            | Prim::TextLe
            | Prim::TextGt
            | Prim::TextGe
            | Prim::TextBytes
            | Prim::TextTrim
            | Prim::TextLower
            | Prim::TextStartsWith
            | Prim::TextContains
            | Prim::TextSplit
            | Prim::TextReplace
            | Prim::TextTake
            | Prim::TextDrop => {
                let args = self.terms_of(&args)?;
                self.text(fl, op, &args, types, ty, span).map(Sv::T)
            }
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
            | Prim::ListRemove => self.list_prim(fl, op, args, types, ty, span),
            Prim::SetList
            | Prim::SetOfList
            | Prim::SetSize
            | Prim::SetContains
            | Prim::SetUnion
            | Prim::SetDifference
            | Prim::SetInsert
            | Prim::SetRemove
            | Prim::MapSize
            | Prim::MapKeys
            | Prim::MapValues
            | Prim::MapGet
            | Prim::MapIndex
            | Prim::MapHas
            | Prim::MapRemove => {
                let args = self.terms_of(&args)?;
                self.set_or_map(fl, op, &args, ty, span)
            }
            Prim::BytesList => {
                // The same sequence, of which each is a byte.
                let bytes = self.terms_of(&args)?[0];
                self.each_of(bytes, |s, x| Ok(s.terms.between(0, x, 255)?))?;
                Ok(Sv::T(bytes))
            }
            Prim::BytesSize => {
                let bytes = self.terms_of(&args)?[0];
                Ok(Sv::T(self.size(bytes)?))
            }
            Prim::RangeSize | Prim::RangeList | Prim::RangeHas => {
                let args = self.terms_of(&args)?;
                self.range_prim(fl, op, &args, span)
            }
            Prim::TraceSteps
            | Prim::TraceStates
            | Prim::StepEvent
            | Prim::StepReply
            | Prim::StepBefore
            | Prim::StepAfter
            | Prim::StepAt
            | Prim::WorldAt
            | Prim::MapEntries
            | Prim::IntDivRound
            | Prim::IntWrap
            | Prim::IntWrapMul
            | Prim::IntWrapPow
            | Prim::IntWrapShl
            | Prim::IntWrapShr
            | Prim::IntSplit
            | Prim::IntTrailingZeros
            | Prim::IntLeadingZeros
            | Prim::IntCountOnes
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
            | Prim::ExactSum
            | Prim::FloatRatio
            | Prim::FloatAdd
            | Prim::FloatSub
            | Prim::FloatMul
            | Prim::FloatDiv
            | Prim::FloatPow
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
            | Prim::FloatSum
            | Prim::DateYear
            | Prim::DateMonth
            | Prim::DateDay
            | Prim::DateWeekday
            | Prim::UrlScheme
            | Prim::UrlHost
            | Prim::UrlPort
            | Prim::UrlPath
            | Prim::UrlQuery
            | Prim::UrlFragment
            | Prim::BytesIndex
            | Prim::BytesTake
            | Prim::BytesDrop
            | Prim::BytesConcat
            | Prim::BytesText
            | Prim::BytesOfList
            | Prim::BytesOfInt
            | Prim::BytesInt
            | Prim::BytesLt
            | Prim::BytesLe
            | Prim::BytesGt
            | Prim::BytesGe
            | Prim::ArrayIndex
            | Prim::ArrayFill
            | Prim::AtomicNew
            | Prim::AtomicValue
            | Prim::AtomicLoad
            | Prim::AtomicStore
            | Prim::AtomicAdd
            | Prim::AtomicReplaceIf
            | Prim::TextMatches
            | Prim::RangeHasOf
            | Prim::DataField => lost(span, format!("`{}`", op.name())),
        }
    }

    pub(super) fn terms_of(&mut self, args: &[Sv<'l>]) -> R<Vec<TermId>> {
        args.iter().map(|v| self.term(v)).collect()
    }

    /// The operation under its own name, of which only is known what is stated beside it; on constants, what the
    /// evaluator gives. For one that neither fails nor stops on these values.
    pub(super) fn primitive(&mut self, op: Prim, args: &[TermId], types: &[LTy], ty: &LTy) -> R {
        let sort = self.sorts.sort(&mut self.terms, ty)?;
        if let Some(known) = self.worked_out(op, args, types, ty)? {
            return Ok(known);
        }
        self.means(Meaning::Prim(op, types.to_vec(), ty.clone()), args, sort)
    }

    fn worked_out(&mut self, op: Prim, args: &[TermId], types: &[LTy], ty: &LTy) -> R<Option<TermId>> {
        let mut values = Vec::with_capacity(args.len());
        for (&a, t) in args.iter().zip(types) {
            let Some(v) = ground(&self.sorts, &self.terms, a) else { return Ok(None) };
            let Some(v) = value(&mut self.sorts, &mut self.terms, &v, t)? else { return Ok(None) };
            values.push(v);
        }
        let nowhere = Span { file: spec_lang_syntax::FileId(0), lo: 0, hi: 0 };
        let Ok(v) = self.machine.apply_prim(op, values, nowhere) else { return Ok(None) };
        let Some(v) = val(&mut self.sorts, &mut self.terms, &v, ty)? else { return Ok(None) };
        let sort = self.sorts.sort(&mut self.terms, ty)?;
        Ok(Some(quote(&mut self.sorts, &mut self.terms, &v, sort)?))
    }

    fn text(&mut self, fl: &mut Flow<'l>, op: Prim, args: &[TermId], types: &[LTy], ty: &LTy, span: Span) -> R {
        use crate::claim::{End, Kind};
        if op == Prim::TextSize {
            return self.size_of_text(args[0]);
        }
        if matches!(op, Prim::TextSplit | Prim::TextReplace) {
            let empty = self.sorts.literal(&mut self.terms, "")?;
            let same = self.terms.eq(args[1], empty)?;
            let some = self.terms.not(same)?;
            let end = End::Stop { code: "E-CLAIM", span, says: String::new() };
            self.claim(fl, some, Kind::Need, span, end, op.name())?;
        }
        let made = self.primitive(op, args, types, ty)?;
        let sort = self.terms.bank.sort_of(made)?;
        if sort == self.sorts.text {
            let (new, old) = (self.size_of_text(made)?, self.size_of_text(args[0])?);
            if matches!(op, Prim::TextTrim | Prim::TextTake | Prim::TextDrop) {
                let less = self.terms.le(new, old)?;
                self.fact(less, super::Since::Always);
            }
            if op == Prim::TextTake {
                // The first `n`, none when `n` is negative.
                let zero = self.terms.int(0)?;
                let none = self.terms.le(args[1], zero)?;
                let most = self.terms.ite(none, zero, args[1])?;
                let less = self.terms.le(new, most)?;
                self.fact(less, super::Since::Always);
            }
        } else if sort != Bank::BOOL {
            self.size(made)?;
        }
        Ok(made)
    }
}

/// Whether a number of this type has a width, whatever its unit.
pub(super) fn is_word(t: &LTy) -> bool {
    match t {
        LTy::Word(_) => true,
        LTy::Qty(of, _) => is_word(of),
        _ => false,
    }
}
