//! Numbers that are no plain `Int`, literals with a prefix, and what is called on a type of either
//! (`docs/idea/28-standard-library.md`).

use super::{Env, runtime};
use crate::display::show;
use crate::error::{Halt, Halted};
use crate::interp::Interp;
use crate::stdlib::word_of;
use crate::value::{Dec, RangeValue, Value};
use spec_lang_diag::Diag;
use spec_lang_ir::num::{ArithError, Base, Dim, DimAtom, F64, Num, Ratio, Suffix, Word};
use spec_lang_ir::{BinOp, Expr, Lit, MOST_ITEMS, OnType, Size, TyArg, UnOp, relative};
use spec_lang_syntax::Span;
use spec_lang_types::{Type, TypeArg};
use std::cmp::Ordering;
use std::rc::Rc;

/// The unit of a number without one.
static PLAIN: Dim = Dim::NONE;

/// Nanoseconds in the second a `Float` beside a `Time` counts in.
const SECOND: i128 = 1_000_000_000;

/// The length of so many nanoseconds, `None` where they are past 128 bits.
fn time(nanos: Option<i128>, span: Span) -> Halted<Value> {
    nanos.map(Value::Time).ok_or_else(|| runtime(span, "a Time beyond 128 bits of nanoseconds"))
}

/// The answer of exact arithmetic, or how it ends without one.
pub(crate) fn exact<T>(answer: Result<T, ArithError>, span: Span) -> Halted<T> {
    answer.map_err(|e| match e {
        ArithError::DivByZero => Halt::fail("DivByZero"),
        ArithError::NotFinite => Halt::fail("NotFinite"),
        ArithError::TooLarge | ArithError::Inexact => runtime(span, "a number beyond the engine's 128 bits"),
    })
}

/// A decimal, or how it ends without one. With a scale it is kept in units of its last digit, and those have 128 bits.
pub(crate) fn decimal(value: Result<Ratio, ArithError>, scale: Option<u32>, span: Span) -> Halted<Value> {
    let value = exact(value, span)?;
    if let Some(digits) = scale {
        exact(value.exactly(digits), span)?;
    }
    Ok(Value::Dec(Dec { value, scale }))
}

/// A number without its unit, and that.
fn parts(v: &Value) -> (&Value, &Dim) {
    match v {
        Value::Qty(x, unit) => (x, unit),
        _ => (v, &PLAIN),
    }
}

/// The number `x` with a unit; without one it is `x`.
pub(crate) fn with_unit(x: Value, unit: &Dim) -> Value {
    if unit.is_none() { x } else { Value::Qty(Rc::new(x), Rc::new(unit.clone())) }
}

/// `a op b` of two words of one width, or of one and an exponent or a number of bits; `None` of anything else. What does
/// not fit wraps. `told` is how a reader gets a value of the operation.
fn words(op: BinOp, a: &Value, b: &Value, span: Span, told: impl Fn(&Value) -> String) -> Halted<Option<Value>> {
    let Value::Word(w, x) = a else { return Ok(None) };
    let wrapped = |n: i128| Ok(Some(Value::Word(*w, w.wrap(n))));
    match (op, b) {
        (BinOp::Shl | BinOp::Shr, Value::Int(n) | Value::Word(_, n)) => {
            match u32::try_from(*n).ok().filter(|n| *n < w.bits()) {
                Some(n) => wrapped(if op == BinOp::Shl { x << n } else { x >> n }),
                None => {
                    let what = format!("a shift by {}: a {} has {} bits", told(&Value::Int(*n)), w.name(), w.bits());
                    Err(Diag::error("E-CLAIM", span, what).into())
                }
            }
        }
        (BinOp::Pow, Value::Int(..0)) => Err(Diag::error("E-CLAIM", span, "a negative exponent").into()),
        (BinOp::Pow, Value::Int(n)) => {
            let (mut power, mut square, mut n): (i128, i128, i128) = (1, *x, *n);
            while n > 0 {
                if n % 2 == 1 {
                    power = w.wrap(power.wrapping_mul(square));
                }
                square = w.wrap(square.wrapping_mul(square));
                n /= 2;
            }
            wrapped(power)
        }
        (_, Value::Word(v, y)) if v == w => match op {
            BinOp::Add => wrapped(x + y),
            BinOp::Sub => wrapped(x - y),
            BinOp::Mul => wrapped(x.wrapping_mul(*y)),
            BinOp::Mod if *y == 0 => Err(Halt::fail("DivByZero")),
            BinOp::Mod => wrapped((x % y + y) % y),
            BinOp::Band => wrapped(x & y),
            BinOp::Bor => wrapped(x | y),
            BinOp::Bxor => wrapped(x ^ y),
            _ => Ok(None),
        },
        _ => Ok(None),
    }
}

/// The value of a literal with a prefix.
pub(crate) fn literal(l: &Lit) -> Value {
    match l {
        Lit::Bytes(bytes) => Value::Bytes(bytes.as_slice().into()),
        Lit::Date(d) => Value::Date(*d),
        Lit::Url(t) => Value::Url(t.as_str().into()),
        Lit::Regex(pattern) => Value::Regex(pattern.clone()),
    }
}

impl Interp<'_> {
    /// `5`, `0.5`, `10ms`, `19.99USD`: a value of the type that its place made of it. In a body of core, which has none,
    /// the suffix says it.
    pub(crate) fn number(&mut self, e: &Expr, n: &Num) -> Halted<Value> {
        let span = e.span;
        match (self.typed.ty(e), &n.suffix) {
            (Some(Type::Decimal(scale, unit)), _) => Ok(with_unit(decimal(n.ratio(), scale.digits(unit), span)?, unit)),
            (Some(Type::Float(unit)), _) => Ok(with_unit(Value::Float(exact(n.float(), span)?), unit)),
            // A `-` before it makes `128i8` the least one: the sum of the two wraps to it.
            (Some(Type::Word(word)), _) => Ok(Value::Word(*word, word.wrap(exact(n.whole(), span)?))),
            (_, Suffix::Time(_)) => Ok(Value::Time(exact(n.whole(), span)?)),
            (Some(Type::Int(unit)), _) if unit.is_none() => Ok(Value::Int(exact(n.whole(), span)?)),
            _ => Err(Halt::unsupported(span, "a number of this type")),
        }
    }

    /// `-x`, `+x`.
    pub(super) fn signed(&mut self, op: UnOp, x: Value, span: Span) -> Halted<Value> {
        let (number, unit) = parts(&x);
        let turned = match (op, number) {
            (UnOp::Pos, _) => number.clone(),
            (UnOp::Neg, Value::Time(t)) => time(t.checked_neg(), span)?,
            (UnOp::Neg, Value::Float(x)) => Value::Float(F64::new(-x.get())),
            (UnOp::Neg, Value::Word(word, n)) => Value::Word(*word, word.wrap(-n)),
            (UnOp::Neg, Value::Dec(x)) => decimal(Ratio::ZERO.sub(x.value), x.scale, span)?,
            _ => return Err(Halt::unsupported(span, "the sign of this number")),
        };
        Ok(with_unit(turned, unit))
    }

    /// `a op b`, where one of them at least is no plain `Int`.
    pub(super) fn measures(&mut self, op: BinOp, a: Value, b: Value, span: Span) -> Halted<Value> {
        use Value::{Float, Int, Time};
        // `1 shl n` of an Int, by a word.
        if let (BinOp::Shl | BinOp::Shr, Int(_), Value::Word(_, n)) = (op, &a, &b) {
            return self.arith(op, a, Int(*n), span);
        }
        if let Some(word) = words(op, &a, &b, span, |v| self.told(span, v))? {
            return Ok(word);
        }
        let ((x, u), (y, v)) = (parts(&a), parts(&b));
        let float = |x: &F64, f: fn(f64, f64) -> f64, y: &F64| Float(F64::new(f(x.get(), y.get())));
        let (second, seconds) = (Dim::from(DimAtom::Base(Base::S)), |t: &i128| F64::ratio(*t, SECOND));
        let (number, unit) = match (op, x, y) {
            (BinOp::Add, Time(x), Time(y)) => (time(x.checked_add(*y), span)?, Dim::NONE),
            (BinOp::Sub, Time(x), Time(y)) => (time(x.checked_sub(*y), span)?, Dim::NONE),
            (BinOp::Mul, Int(x), Time(y)) | (BinOp::Mul, Time(x), Int(y)) if u.is_none() && v.is_none() => {
                (time(x.checked_mul(*y), span)?, Dim::NONE)
            }
            (BinOp::Div, Time(x), Time(y)) => (Float(F64::ratio(*x, *y)), Dim::NONE),
            (BinOp::Div, Time(_), Int(_)) => {
                return Err(Diag::error("E-OPEN", span, "a Time by an Int is an open choice: say how to round")
                    .with_note("write `t.div(n * 1ns, floor) * 1ns`, or another rounding")
                    .into());
            }
            (BinOp::Add, Float(x), Float(y)) if u == v => (float(x, |a, b| a + b, y), u.clone()),
            (BinOp::Sub, Float(x), Float(y)) if u == v => (float(x, |a, b| a - b, y), u.clone()),
            (BinOp::Mul, Float(x), Float(y)) => (float(x, |a, b| a * b, y), exact(u.mul(v), span)?),
            (BinOp::Div, Float(x), Float(y)) => (float(x, |a, b| a / b, y), exact(u.div(v), span)?),
            (BinOp::Pow, Float(x), Int(n)) => {
                let power = i32::try_from(*n).map_or(Err(ArithError::TooLarge), |n| u.pow(n));
                let unit = if u.is_none() { Dim::NONE } else { exact(power, span)? };
                (Float(self.float_power(*x, *n, span)?), unit)
            }
            (_, Value::Dec(_) | Int(_), Value::Dec(_) | Int(_)) => match self.decimals(op, (x, u), (y, v), span)? {
                Some(answer) => answer,
                None => return Err(self.does_not_apply(op, &a, &b, span)),
            },
            // A rate: `Money[EUR] * Float[USD/EUR]`.
            (BinOp::Mul, Value::Dec(x), Float(rate)) | (BinOp::Mul, Float(rate), Value::Dec(x)) => {
                (decimal(rate.exact().and_then(|rate| x.value.mul(rate)), None, span)?, exact(u.mul(v), span)?)
            }
            (BinOp::Mul, Float(x), Time(t)) => (float(x, |a, b| a * b, &seconds(t)), exact(u.mul(&second), span)?),
            (BinOp::Mul, Time(t), Float(y)) => (float(&seconds(t), |a, b| a * b, y), exact(v.mul(&second), span)?),
            (BinOp::Div, Float(x), Time(t)) => (float(x, |a, b| a / b, &seconds(t)), exact(u.div(&second), span)?),
            _ => return Err(self.does_not_apply(op, &a, &b, span)),
        };
        Ok(with_unit(number, &unit))
    }

    /// The same of decimals and whole numbers. `*` by a whole number and `+` keep the digits; any other product and every
    /// quotient is exact until somebody rounds it.
    fn decimals(
        &mut self,
        op: BinOp,
        (x, u): (&Value, &Dim),
        (y, v): (&Value, &Dim),
        span: Span,
    ) -> Halted<Option<(Value, Dim)>> {
        let ratio = |v: &Value| match v {
            Value::Dec(d) => (d.value, d.scale),
            Value::Int(n) => (Ratio::from(*n), Some(0)),
            _ => (Ratio::ZERO, None),
        };
        let ((p, s), (q, t)) = (ratio(x), ratio(y));
        let whole = |v: &Value| matches!(v, Value::Int(_));
        let (value, scale, unit) = match op {
            BinOp::Add | BinOp::Sub if whole(x) == whole(y) && u == v => {
                let scale = s.zip(t).map(|(s, t)| s.max(t));
                // Both are brought to units of that digit before they are added.
                for x in [p, q] {
                    decimal(Ok(x), scale, span)?;
                }
                (if op == BinOp::Add { p.add(q) } else { p.sub(q) }, scale, u.clone())
            }
            BinOp::Mul if u.is_none() || v.is_none() => {
                let scale = if whole(x) { t } else { s }.filter(|_| whole(x) || whole(y));
                (p.mul(q), scale, exact(u.mul(v), span)?)
            }
            BinOp::Div if !whole(x) && (v.is_none() || u == v) => (p.div(q), None, exact(u.div(v), span)?),
            BinOp::Pow if u.is_none() && whole(y) => {
                let Ok(n) = u128::try_from(q.num()) else {
                    return Err(Diag::error("E-CLAIM", span, "a negative exponent").into());
                };
                (p.pow(n), None, Dim::NONE)
            }
            _ => return Ok(None),
        };
        Ok(Some((decimal(value, scale, span)?, unit)))
    }

    /// `1.0`, then `n` times by `x`: every step rounds, and in this order.
    fn float_power(&mut self, x: F64, n: i128, span: Span) -> Halted<F64> {
        if n < 0 {
            return Err(Diag::error("E-CLAIM", span, "a negative exponent").into());
        }
        let mut power = F64::new(1.0);
        for _ in 0..n {
            let next = F64::new(power.get() * x.get());
            if next == power {
                break;
            }
            self.tick(span)?;
            power = next;
        }
        Ok(power)
    }

    /// How `a` stands to `b`, where one of them at least is no plain `Int`.
    pub(super) fn order(&self, a: &Value, b: &Value, span: Span) -> Halted<Ordering> {
        if self.one_kind(a, b) { Ok(a.cmp(b)) } else { Err(self.not_one_kind(a, b, span)) }
    }

    /// Whether `<` compares them: numbers of one kind and unit.
    fn one_kind(&self, a: &Value, b: &Value) -> bool {
        let ((x, u), (y, v)) = (parts(a), parts(b));
        std::mem::discriminant(x) == std::mem::discriminant(y) && u == v
    }

    /// `lo..=hi`.
    pub(crate) fn range(&mut self, lo: Value, hi: Value, inclusive: bool, span: Span) -> Halted<Value> {
        match (&lo, &hi) {
            (Value::Int(_), Value::Int(_)) => Ok(Value::Range(Rc::new(RangeValue { lo, hi, inclusive }))),
            (a, b) if !a.is_measure() || !b.is_measure() => {
                let [a, b] = [a, b].map(|v| show(self.prog, v));
                Err(runtime(span, format!("a range needs Int bounds, found {a} and {b}")))
            }
            (a, b) if self.one_kind(a, b) => Ok(Value::Range(Rc::new(RangeValue { lo, hi, inclusive }))),
            (a, b) => Err(self.not_one_kind(a, b, span)),
        }
    }

    /// `x ± by`: from `x - by` to `x + by`, both included. A share is one of the size of `x`.
    pub(super) fn around(&mut self, env: &mut Env, x: &Expr, by: &Expr, span: Span) -> Halted<Value> {
        let share = relative(x, by);
        let (x, by) = (self.eval(env, x)?, self.eval(env, by)?);
        let by = if share {
            let below = match parts(&x).0 {
                Value::Float(x) => x.get() < 0.0,
                Value::Dec(x) => x.value < Ratio::ZERO,
                _ => false,
            };
            let size = if below { self.signed(UnOp::Neg, x.clone(), span)? } else { x.clone() };
            self.arith(BinOp::Mul, size, by, span)?
        } else {
            by
        };
        let lo = self.arith(BinOp::Sub, x.clone(), by.clone(), span)?;
        let hi = self.arith(BinOp::Add, x, by, span)?;
        Ok(Value::Range(Rc::new(RangeValue { lo, hi, inclusive: true })))
    }

    /// `n` as a word, where it is one.
    pub(crate) fn fitting(&self, w: Word, n: i128, span: Span) -> Halted<Value> {
        if (w.min()..=w.max()).contains(&n) {
            return Ok(Value::Word(w, n));
        }
        let n = self.told(span, &Value::Int(n));
        let what = format!("{n} is no {}: those go from {} to {}", w.name(), w.min(), w.max());
        Err(Diag::error("E-CLAIM", span, what).with_note(format!("`{}.wrap(n)` keeps the low bits", w.name())).into())
    }

    /// `u8(n)`: `n` fits, or the claim is broken.
    pub(crate) fn word(&mut self, w: Word, args: Vec<Option<Value>>, span: Span) -> Halted<Value> {
        match args.as_slice() {
            [Some(Value::Int(n))] => self.fitting(w, *n, span),
            _ => Err(Halt::unsupported(span, "a conversion of no Int to a machine word")),
        }
    }

    /// `u8.wrap(n)`, `u32.of_bytes(b, e)`.
    pub(crate) fn on_type(&mut self, w: Word, op: OnType, args: Vec<Option<Value>>, span: Span) -> Halted<Value> {
        match (op, args.as_slice()) {
            (OnType::Wrap, [Some(Value::Int(n))]) => Ok(Value::Word(w, w.wrap(*n))),
            (OnType::OfBytes, [Some(Value::Bytes(b)), Some(e)]) => match self.little(e) {
                Some(little) => word_of(w, b, little).map(|n| Value::Word(w, n)).ok_or_else(|| Halt::fail("BadLayout")),
                None => Err(Halt::unsupported(span, "this order of bytes")),
            },
            _ => Err(Halt::unsupported(span, "a member called on a type")),
        }
    }

    /// `Array(fill: x)`: `x` as often as the type says.
    pub(super) fn array_fill(&mut self, env: &mut Env, e: &Expr, x: &Expr) -> Halted<Value> {
        let size = match self.typed.ty(e) {
            Some(Type::Array(_, n)) => env.found(&[TypeArg::Ty((**n).clone())]).pop(),
            _ => None,
        };
        let Some(TyArg::Size(Size::Is(n))) = size else {
            return Err(runtime(e.span, "nobody says how many items the array has"));
        };
        // Computed from a value parameter, it was not known before.
        let Some(n) = usize::try_from(n).ok().filter(|_| n <= MOST_ITEMS) else {
            let what = format!("an array holds 0 to {MOST_ITEMS} items, and this one {n}");
            return Err(Diag::error("E-CLAIM", e.span, what).into());
        };
        let v = self.eval(env, x)?;
        Ok(Value::Array(Rc::new(vec![v; n])))
    }
}
