//! Numbers: what each is stored as, and the primitive that computes with it (`README.md`, "Primitives").
//!
//! A length of time, a word and a decimal with digits are whole numbers to a primitive, whatever unit they have. A
//! decimal nobody has rounded is a fraction; one with digits becomes a fraction where the other operand is one, or has
//! other digits.

use super::{Code, R};
use crate::node::*;
use crate::prim::Prim;
use crate::ty::LTy;
use spec_lang_ir as ir;
use spec_lang_ir::num::{Dim, Num, Word};
use spec_lang_ir::{BinOp, CmpOp, Scale};
use spec_lang_syntax::Span;

/// Nanoseconds in the second a `Float` beside a `Time` counts in.
const SECOND: i128 = 1_000_000_000;

/// The most digits a literal has after its point.
const MOST_DIGITS: u32 = 38;

/// `Decimal`, `Decimal[s]` or `Money`, without its unit.
pub(super) fn decimal(scale: Scale, unit: &Dim) -> LTy {
    scale.digits(unit).map_or(LTy::Exact, |scale| LTy::Decimal { scale })
}

pub(super) fn with_unit(of: LTy, unit: &Dim) -> LTy {
    if unit.is_none() { of } else { LTy::Qty(Box::new(of), unit.clone()) }
}

/// The type without its unit.
fn number(t: &LTy) -> &LTy {
    if let LTy::Qty(of, _) = t { of } else { t }
}

/// `of` with the unit of `t`.
fn like(t: &LTy, of: LTy) -> LTy {
    if let LTy::Qty(_, unit) = t { LTy::Qty(Box::new(of), unit.clone()) } else { of }
}

fn is_decimal(t: &LTy) -> bool {
    matches!(number(t), LTy::Decimal { .. } | LTy::Exact)
}

pub(super) fn int(n: impl Into<i128>, span: Span) -> Expr {
    Expr::new(ExprKind::Int(n.into()), LTy::Int, span)
}

/// The width of a word, as the primitives on bits take it.
pub(super) fn width(w: Word, span: Span) -> [Expr; 2] {
    [int(w.bits(), span), Expr::new(ExprKind::Bool(w.min() < 0), LTy::Bool, span)]
}

fn wrap(x: Expr, w: Word, span: Span) -> Expr {
    let [bits, signed] = width(w, span);
    Expr::prim(Prim::IntWrap, vec![x, bits, signed], LTy::Word(w), span)
}

/// `x` where a number of items or of bits belongs, which a word of any width may be.
pub(super) fn count(x: Expr) -> Expr {
    let span = x.span;
    if let LTy::Word(_) = x.ty { Expr::new(ExprKind::Cast(Box::new(x)), LTy::Int, span) } else { x }
}

/// The exact value of `x`.
fn exact(x: Expr) -> Expr {
    let (span, ty) = (x.span, like(&x.ty, LTy::Exact));
    let scale = match number(&x.ty) {
        LTy::Decimal { scale } => *scale,
        LTy::Int => 0,
        LTy::Float => return Expr::prim(Prim::FloatExact, vec![x], ty, span),
        _ => return x,
    };
    Expr::prim(Prim::ExactOf, vec![x, int(scale, span)], ty, span)
}

/// `x` with the digits of `to`, which has as many at least.
fn widened(x: Expr, to: &LTy) -> Expr {
    match (number(&x.ty), number(to)) {
        (LTy::Decimal { scale }, LTy::Decimal { scale: digits }) if scale < digits => {
            let (span, ty) = (x.span, like(&x.ty, LTy::Decimal { scale: *digits }));
            let by = int(10i128.pow((digits - scale).min(MOST_DIGITS)), span);
            Expr::prim(Prim::IntMul, vec![x, by], ty, span)
        }
        (_, LTy::Exact) => exact(x),
        _ => x,
    }
}

/// What `a + b` is of two decimals: with the digits of the one that has more.
fn wider(a: &LTy, b: &LTy) -> LTy {
    match (number(a), number(b)) {
        (LTy::Decimal { scale }, LTy::Decimal { scale: other }) if scale < other => b.clone(),
        (LTy::Decimal { .. }, LTy::Exact) => b.clone(),
        _ => a.clone(),
    }
}

/// The seconds in a `Time`.
fn seconds(t: Expr) -> Expr {
    let (span, second) = (t.span, Dim::from(ir::num::DimAtom::Base(ir::num::Base::S)));
    Expr::prim(Prim::FloatRatio, vec![t, int(SECOND, span)], with_unit(LTy::Float, &second), span)
}

/// The size of `x`.
pub(super) fn abs(x: Expr) -> Expr {
    let op = match number(&x.ty) {
        LTy::Float => Prim::FloatAbs,
        LTy::Exact => Prim::ExactAbs,
        _ => Prim::IntAbs,
    };
    let (span, ty) = (x.span, x.ty.clone());
    Expr::prim(op, vec![x], ty, span)
}

/// The primitives of `min`, `max`, `clamp` for `of`.
fn extreme(name: &str, of: &LTy) -> Option<Prim> {
    Some(match (name, number(of)) {
        ("min", LTy::Float) => Prim::FloatMin,
        ("max", LTy::Float) => Prim::FloatMax,
        ("clamp", LTy::Float) => Prim::FloatClamp,
        ("min", LTy::Exact) => Prim::ExactMin,
        ("max", LTy::Exact) => Prim::ExactMax,
        ("clamp", LTy::Exact) => Prim::ExactClamp,
        ("min", _) => Prim::IntMin,
        ("max", _) => Prim::IntMax,
        ("clamp", _) => Prim::IntClamp,
        _ => return None,
    })
}

/// `<` and the others, of two of `of`. `None`: they have no order.
fn order(op: CmpOp, of: &LTy) -> Option<Prim> {
    let [int, exact, float, text, bytes] = match op {
        CmpOp::Lt => [Prim::IntLt, Prim::ExactLt, Prim::FloatLt, Prim::TextLt, Prim::BytesLt],
        CmpOp::Le => [Prim::IntLe, Prim::ExactLe, Prim::FloatLe, Prim::TextLe, Prim::BytesLe],
        CmpOp::Gt => [Prim::IntGt, Prim::ExactGt, Prim::FloatGt, Prim::TextGt, Prim::BytesGt],
        CmpOp::Ge => [Prim::IntGe, Prim::ExactGe, Prim::FloatGe, Prim::TextGe, Prim::BytesGe],
        CmpOp::Eq | CmpOp::Ne | CmpOp::In => return None,
    };
    match number(of) {
        LTy::Int | LTy::Time | LTy::Date | LTy::Word(_) | LTy::Decimal { .. } | LTy::Never => Some(int),
        LTy::Exact => Some(exact),
        LTy::Float => Some(float),
        LTy::Text => Some(text),
        LTy::Bytes => Some(bytes),
        _ => None,
    }
}

/// Whether evaluating `x` twice, or later, is evaluating it once.
pub(super) fn is_plain(x: &Expr) -> bool {
    match &x.kind {
        ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Local(_) | ExprKind::Const(_) | ExprKind::State(_) => true,
        ExprKind::Field { recv, .. } => is_plain(recv),
        ExprKind::Prim { op: Prim::ExactOf, args, .. } => args.iter().all(is_plain),
        _ => false,
    }
}

impl<'p> Code<'_, 'p> {
    /// `5`, `0.5`, `10ms`, `19.99USD`: a value of the type that its place made of it.
    pub(super) fn literal(&mut self, e: &'p ir::Expr, n: &Num) -> R<ExprKind> {
        let ty = self.ty(e)?;
        let kind = match number(&ty) {
            LTy::Float => n.float().ok().map(ExprKind::Float),
            LTy::Decimal { scale } => n.ratio().and_then(|x| x.exactly(*scale)).ok().map(ExprKind::Int),
            LTy::Exact => n.ratio().ok().and_then(|x| {
                let (units, scale) = (0..=MOST_DIGITS).find_map(|scale| Some((x.exactly(scale).ok()?, scale)))?;
                let args = vec![int(units, e.span), int(scale, e.span)];
                Some(ExprKind::Prim { op: Prim::ExactOf, args, fits: false, divides: false })
            }),
            // A `-` before it makes `128i8` the least one: the sum of the two wraps to it.
            LTy::Word(w) => n.whole().ok().map(|n| ExprKind::Int(w.wrap(n))),
            LTy::Int | LTy::Time | LTy::Never => n.whole().ok().map(ExprKind::Int),
            _ => None,
        };
        kind.ok_or_else(|| self.unsupported(e.span, "a number of this type"))
    }

    /// `-x`.
    pub(super) fn negated(&mut self, x: Expr, span: Span) -> Expr {
        let ty = x.ty.clone();
        match number(&ty) {
            LTy::Float => Expr::prim(Prim::FloatNeg, vec![x], ty, span),
            LTy::Exact => Expr::prim(Prim::ExactNeg, vec![x], ty, span),
            LTy::Word(w) => wrap(Expr::prim(Prim::IntNeg, vec![x], LTy::Int, span), *w, span),
            _ => Expr::prim(Prim::IntNeg, vec![x], ty, span),
        }
    }

    /// `l op r`, which is a `ty`.
    pub(super) fn arithmetic(&mut self, op: BinOp, l: Expr, r: Expr, ty: LTy, span: Span) -> R<Expr> {
        use BinOp::{Add, Div, Mod, Mul, Pow, Shl, Shr, Sub};
        // An operand that never gives a value leaves nothing to compute.
        let of = if l.ty == LTy::Never { r.ty.clone() } else { l.ty.clone() };
        let with = if r.ty == LTy::Never { l.ty.clone() } else { r.ty.clone() };
        let refused = format!("`{op:?}` on these values");
        let (op, args) = match (op, number(&of), number(&with)) {
            (_, LTy::Word(w), _) => {
                return self.of_words(op, *w, l, r, span).ok_or_else(|| self.unsupported(span, refused));
            }
            (Shl, LTy::Int | LTy::Never, _) => (Prim::IntShl, vec![l, count(r)]),
            (Shr, LTy::Int | LTy::Never, _) => (Prim::IntShr, vec![l, count(r)]),

            // Days beside days; a sum is a day only where the calendar has it, which the cast asks.
            (Sub, LTy::Date, LTy::Date) => (Prim::IntSub, vec![l, r]),
            (Add | Sub, LTy::Date, _) => {
                let days = if op == Add { Prim::IntAdd } else { Prim::IntSub };
                let day = Expr::prim(days, vec![l, r], LTy::Int, span);
                return Ok(Expr::new(ExprKind::Cast(Box::new(day)), ty, span));
            }
            (Add, LTy::Int | LTy::Time | LTy::Never, _) => (Prim::IntAdd, vec![l, r]),
            (Sub, LTy::Int | LTy::Time | LTy::Never, _) => (Prim::IntSub, vec![l, r]),
            (Mul, LTy::Int | LTy::Never, LTy::Int | LTy::Time | LTy::Decimal { .. } | LTy::Never)
            | (Mul, LTy::Time | LTy::Decimal { .. }, LTy::Int) => (Prim::IntMul, vec![l, r]),
            (Mod, LTy::Int | LTy::Never, _) => (Prim::IntMod, vec![l, r]),
            (Pow, LTy::Int | LTy::Never, _) => (Prim::IntPow, vec![l, r]),
            (BinOp::Band, LTy::Int | LTy::Never, _) => (Prim::IntBand, vec![l, r]),
            (BinOp::Bor, LTy::Int | LTy::Never, _) => (Prim::IntBor, vec![l, r]),
            (BinOp::Bxor, LTy::Int | LTy::Never, _) => (Prim::IntBxor, vec![l, r]),
            (Div, LTy::Time, LTy::Time) => (Prim::FloatRatio, vec![l, r]),

            (Add, LTy::Float, LTy::Float) => (Prim::FloatAdd, vec![l, r]),
            (Sub, LTy::Float, LTy::Float) => (Prim::FloatSub, vec![l, r]),
            (Mul, LTy::Float, LTy::Float) => (Prim::FloatMul, vec![l, r]),
            (Div, LTy::Float, LTy::Float) => (Prim::FloatDiv, vec![l, r]),
            (Mul, LTy::Float, LTy::Time) => (Prim::FloatMul, vec![l, seconds(r)]),
            (Mul, LTy::Time, LTy::Float) => (Prim::FloatMul, vec![seconds(l), r]),
            (Div, LTy::Float, LTy::Time) => (Prim::FloatDiv, vec![l, seconds(r)]),
            (Pow, LTy::Float, _) => (Prim::FloatPow, vec![l, r]),

            (Add | Sub, LTy::Decimal { .. } | LTy::Exact, _) => {
                let is_exact = *number(&ty) == LTy::Exact;
                let op = match (op, is_exact) {
                    (Add, false) => Prim::IntAdd,
                    (Add, true) => Prim::ExactAdd,
                    (_, false) => Prim::IntSub,
                    (_, true) => Prim::ExactSub,
                };
                (op, vec![widened(l, &ty), widened(r, &ty)])
            }
            // A rate, `Money[EUR] * Float[USD/EUR]`, is what its Float is exactly.
            (Mul, LTy::Decimal { .. } | LTy::Exact, _) | (Mul, _, LTy::Decimal { .. } | LTy::Exact) => {
                (Prim::ExactMul, vec![exact(l), exact(r)])
            }
            (Div, LTy::Decimal { .. } | LTy::Exact, _) => (Prim::ExactDiv, vec![exact(l), exact(r)]),
            (Pow, LTy::Decimal { .. } | LTy::Exact, _) => (Prim::ExactPow, vec![exact(l), r]),

            (Add, LTy::List(_), _) => (Prim::ListConcat, vec![l, r]),
            (Add, LTy::Bytes, _) => (Prim::BytesConcat, vec![l, r]),
            (Add, LTy::Set(_), _) => (Prim::SetUnion, vec![l, r]),
            (Sub, LTy::Set(_), _) => (Prim::SetDifference, vec![l, r]),
            _ => return Err(self.unsupported(span, refused)),
        };
        Ok(Expr::prim(op, args, ty, span))
    }

    /// `l op r` of words, which wraps. `None`: words have no `op`.
    fn of_words(&mut self, op: BinOp, w: Word, l: Expr, r: Expr, span: Span) -> Option<Expr> {
        let [bits, signed] = width(w, span);
        let whole = |op, args| Expr::prim(op, args, LTy::Int, span);
        let word = |op, args| Expr::prim(op, args, LTy::Word(w), span);
        // The primitives on bits take no number below 0.
        let on_bits = |op, l: Expr, r: Expr| {
            if w.min() == 0 {
                return word(op, vec![l, r]);
            }
            let low = |x| {
                let unsigned = Expr::new(ExprKind::Bool(false), LTy::Bool, span);
                whole(Prim::IntWrap, vec![x, int(w.bits(), span), unsigned])
            };
            wrap(whole(op, vec![low(l), low(r)]), w, span)
        };
        Some(match op {
            BinOp::Add => wrap(whole(Prim::IntAdd, vec![l, r]), w, span),
            BinOp::Sub => wrap(whole(Prim::IntSub, vec![l, r]), w, span),
            BinOp::Mul => word(Prim::IntWrapMul, vec![l, r, bits, signed]),
            BinOp::Pow => word(Prim::IntWrapPow, vec![l, r, bits, signed]),
            BinOp::Mod => word(Prim::IntMod, vec![l, r]),
            BinOp::Shl => word(Prim::IntWrapShl, vec![l, count(r), bits, signed]),
            BinOp::Shr => word(Prim::IntWrapShr, vec![l, count(r), bits]),
            BinOp::Band => on_bits(Prim::IntBand, l, r),
            BinOp::Bor => on_bits(Prim::IntBor, l, r),
            BinOp::Bxor => on_bits(Prim::IntBxor, l, r),
            _ => return None,
        })
    }

    /// What a comparison compares: decimals of different digits as the fractions they are, a range by its ends.
    pub(super) fn comparable(&mut self, operands: Vec<Expr>) -> R<Vec<Expr>> {
        let of = |e: &Expr| if let LTy::Range(item) = &e.ty { (**item).clone() } else { e.ty.clone() };
        let mut digits = operands.iter().map(of).filter(is_decimal);
        let first = digits.next();
        if digits.all(|t| Some(&t) == first.as_ref()) {
            return Ok(operands);
        }
        let fractions = operands.into_iter().map(|e| match (e.kind, e.ty) {
            (ExprKind::Range { lo, hi, inclusive }, _) => {
                let (lo, hi) = (exact(*lo), exact(*hi));
                let ty = LTy::range(lo.ty.clone());
                Ok(Expr::new(ExprKind::Range { lo: Box::new(lo), hi: Box::new(hi), inclusive }, ty, e.span))
            }
            (kind, LTy::Range(item)) if *number(&item) == LTy::Exact => Ok(Expr::new(kind, LTy::Range(item), e.span)),
            (_, LTy::Range(_)) => Err(self.unsupported(e.span, "a range of numbers with other digits")),
            (kind, ty) if is_decimal(&ty) => Ok(exact(Expr::new(kind, ty, e.span))),
            (kind, ty) => Ok(Expr::new(kind, ty, e.span)),
        });
        fractions.collect()
    }

    /// The primitive of `<` between two values, the second at `span`.
    pub(super) fn ordered(&self, op: CmpOp, a: &LTy, b: &LTy, span: Span) -> R<Prim> {
        let of = if *a == LTy::Never { b } else { a };
        order(op, of).ok_or_else(|| self.unsupported(span, "an order of these values"))
    }

    /// `x ± by`: from `x - by` to `x + by`. A share is one of the size of `x`.
    pub(super) fn around(&mut self, x: &'p ir::Expr, by: &'p ir::Expr, span: Span) -> R<Expr> {
        let share = ir::relative(x, by);
        let (mut x, mut by) = (self.expr(x)?, self.expr(by)?);
        let mut lets = Vec::new();
        let mut once = |code: &mut Self, what: &str, x: Expr| {
            let (name, ty, at) = (code.name(what), x.ty.clone(), x.span);
            let kind = StmtKind::Let { name: name.clone(), mutable: false, ty: ty.clone(), check: None, value: x };
            lets.push(Stmt::new(kind, at));
            Expr::new(ExprKind::Local(name), ty, at)
        };
        if !(is_plain(&x) && is_plain(&by)) {
            x = once(self, "x", x);
        }
        if share {
            let ty = if is_decimal(&x.ty) { like(&x.ty, LTy::Exact) } else { x.ty.clone() };
            by = self.arithmetic(BinOp::Mul, abs(x.clone()), by, ty, span)?;
        }
        if !is_plain(&by) {
            by = once(self, "by", by);
        }
        let ty = wider(&x.ty, &by.ty);
        let lo = self.arithmetic(BinOp::Sub, x.clone(), by.clone(), ty.clone(), span)?;
        let hi = self.arithmetic(BinOp::Add, x, by, ty.clone(), span)?;
        let ty = LTy::range(ty);
        let range =
            Expr::new(ExprKind::Range { lo: Box::new(lo), hi: Box::new(hi), inclusive: true }, ty.clone(), span);
        if lets.is_empty() {
            return Ok(range);
        }
        lets.push(Stmt::new(StmtKind::Return(Some(range)), span));
        Ok(Expr::new(ExprKind::Block(Block { stmts: lets, ty: ty.clone(), span }), ty, span))
    }

    /// `n.float`, `n.decimal`, `w.int`; `None` of anything else.
    pub(super) fn number_prop(&self, x: Expr, name: &str, ty: LTy, span: Span) -> Result<Expr, Expr> {
        match (number(&x.ty), name) {
            (LTy::Int, "float") => Ok(Expr::prim(Prim::FloatRatio, vec![x, int(1, span)], ty, span)),
            (LTy::Int, "decimal") => Ok(Expr::prim(Prim::ExactOf, vec![x, int(0, span)], ty, span)),
            (LTy::Word(_), "int") => Ok(Expr::new(ExprKind::Cast(Box::new(x)), ty, span)),
            _ => Err(x),
        }
    }

    /// `x.name(args)` of a number, which is a `ty`.
    pub(super) fn number_method(&mut self, x: Expr, name: &str, args: Vec<Expr>, ty: LTy, span: Span) -> R<Expr> {
        let refuse = |code: &Self| code.unsupported(span, format!("`.{name}(..)` of this value"));
        let of = number(&x.ty).clone();
        let call = |op, x, args: Vec<Expr>, ty| Ok(Expr::prim(op, std::iter::once(x).chain(args).collect(), ty, span));
        if let Some(op) = extreme(name, &of) {
            return if args.iter().all(|a| a.ty == x.ty || a.ty == LTy::Never) {
                call(op, x, args, ty)
            } else {
                Err(refuse(self))
            };
        }
        match (name, &of, args.as_slice()) {
            ("abs", _, []) => Ok(abs(x)),
            ("sqrt", LTy::Float, []) => call(Prim::FloatSqrt, x, args, ty),
            ("round", LTy::Float, [_]) => call(Prim::FloatRound, x, args, ty),
            ("round", LTy::Decimal { .. } | LTy::Exact, [mode]) => match number(&ty) {
                LTy::Decimal { scale } => {
                    call(Prim::ExactRound, exact(x), vec![int(*scale, span), mode.clone()], ty.clone())
                }
                _ => Err(refuse(self)),
            },
            ("div", LTy::Int | LTy::Time | LTy::Word(_), [..]) => call(Prim::IntDivRound, x, args, ty),
            // Both in units of one last digit: how often one goes into the other.
            ("div", LTy::Decimal { .. }, [b, _]) if b.ty == x.ty => call(Prim::IntDivRound, x, args, ty),
            ("div", LTy::Decimal { .. } | LTy::Exact, [b, mode]) => {
                let times = Expr::prim(Prim::ExactDiv, vec![exact(x), exact(b.clone())], LTy::Exact, span);
                call(Prim::ExactRound, times, vec![int(0, span), mode.clone()], ty)
            }
            ("split", LTy::Decimal { .. }, [_]) => call(Prim::IntSplit, x, args, ty),
            ("to_bytes", LTy::Word(w), [order]) => self.to_bytes(x, *w, order, span),
            ("invert", LTy::Word(w), []) => {
                Ok(wrap(Expr::prim(Prim::IntSub, vec![int(-1, span), x], LTy::Int, span), *w, span))
            }
            ("trailing_zeros", LTy::Word(w), []) => call(Prim::IntTrailingZeros, x, vec![int(w.bits(), span)], ty),
            ("leading_zeros", LTy::Word(w), []) => call(Prim::IntLeadingZeros, x, vec![int(w.bits(), span)], ty),
            ("count_ones", LTy::Word(w), []) => call(Prim::IntCountOnes, x, vec![int(w.bits(), span)], ty),
            _ => Err(refuse(self)),
        }
    }

    /// `xs.sum()`, `xs.sum(f)`: whole numbers one by one, fractions and floats as the list of them.
    pub(super) fn sum(&self, list: Expr, f: Option<Expr>, ty: LTy, span: Span) -> Expr {
        let op = match number(&ty) {
            LTy::Float => Prim::FloatSum,
            LTy::Exact => Prim::ExactSum,
            _ => {
                let op = if f.is_some() { Prim::ListSumBy } else { Prim::ListSum };
                return Expr::prim(op, std::iter::once(list).chain(f).collect(), ty, span);
            }
        };
        let numbers = match f {
            Some(f) => {
                let of = if let LTy::Func(_, result) = &f.ty { (**result).clone() } else { ty.clone() };
                Expr::prim(Prim::ListMap, vec![list, f], LTy::list(of), span)
            }
            None => list,
        };
        Expr::prim(op, vec![numbers], ty, span)
    }

    /// `u8(n)`, `u8.wrap(n)`.
    pub(super) fn of_word(&mut self, w: Word, wraps: bool, args: &'p [Option<ir::Expr>], span: Span) -> R<ExprKind> {
        let [Some(n)] = args else { return Err(self.unsupported(span, "a word of no number")) };
        let n = self.expr(n)?;
        Ok(if wraps { wrap(n, w, span).kind } else { ExprKind::Cast(Box::new(n)) })
    }
}

/// The digits that a range of `ty` counts its ends in; `None` where they are Floats.
pub(super) fn digits(ty: &ir::Ty) -> Option<u32> {
    match ty {
        ir::Ty::Qty(of, unit) => match &**of {
            ir::Ty::Decimal(scale) => scale.digits(unit),
            _ => None,
        },
        ir::Ty::Decimal(scale) => scale.digits(&Dim::NONE),
        _ => None,
    }
}
