//! Operators, comparisons and indexing.

use super::{Env, runtime};
use crate::display::show;
use crate::error::{Halt, Halted, Missed};
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_diag::Diag;
use spec_lang_ir::num::Word;
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use std::rc::Rc;

/// The day that many days from 1970-01-01.
fn date(days: Option<i128>, span: Span) -> Halted<Value> {
    let day = days.and_then(Date::from_days).map(Value::Date);
    let no_day =
        || Diag::error("E-CLAIM", span, format!("no Date: the calendar has {} to {}", Date::FIRST, Date::LAST));
    day.ok_or_else(|| no_day().into())
}

pub(crate) fn overflow(span: Span) -> Halt {
    runtime(span, "an Int beyond the engine's 128-bit range (the language's Int is unbounded; this engine is not)")
}

impl Interp<'_> {
    pub(crate) fn unary(&mut self, op: UnOp, v: Value, span: Span) -> Halted<Value> {
        match (op, v) {
            (UnOp::Not, Value::Bool(b)) => Ok(Value::Bool(!b)),
            (UnOp::Neg, Value::Int(n)) => n.checked_neg().map(Value::Int).ok_or_else(|| overflow(span)),
            (UnOp::Pos, Value::Int(n)) => Ok(Value::Int(n)),
            (UnOp::Neg | UnOp::Pos, v) if v.is_measure() => self.signed(op, v, span),
            (op, v) => {
                Err(Diag::error("E-TYPE-MISMATCH", span, format!("`{op:?}` does not apply to {}", show(self.prog, &v)))
                    .into())
            }
        }
    }

    pub(super) fn bool_of(&mut self, env: &mut Env, e: &Expr) -> Halted<bool> {
        match self.eval(env, e)? {
            Value::Bool(b) => Ok(b),
            v => Err(self.not_bool(&v, e.span)),
        }
    }

    pub(crate) fn binary(&mut self, env: &mut Env, op: BinOp, l: &Expr, r: &Expr, span: Span) -> Halted<Value> {
        if matches!(op, BinOp::And | BinOp::Or | BinOp::Implies) {
            return self.logic(env, op, l, r, Self::bool_of).map(Value::Bool);
        }
        let a = self.eval(env, l)?;
        let b = self.eval(env, r)?;
        self.arith(op, a, b, span)
    }

    /// `and`, `or`, `implies`: left to right, stops when decided. `of` says whether an operand holds.
    pub(super) fn logic(
        &mut self,
        env: &mut Env,
        op: BinOp,
        l: &Expr,
        r: &Expr,
        mut of: impl FnMut(&mut Self, &mut Env, &Expr) -> Halted<bool>,
    ) -> Halted<bool> {
        let mut part = |it: &mut Self, env: &mut Env, e: &Expr| -> Halted<bool> {
            let holds = of(it, env, e)?;
            it.watch.iter().for_each(|w| w.part(e.span, holds));
            Ok(holds)
        };
        match op {
            BinOp::And => Ok(part(self, env, l)? && part(self, env, r)?),
            BinOp::Or => Ok(part(self, env, l)? || part(self, env, r)?),
            _ => {
                let mark = env.mark();
                let met = part(self, env, l)?;
                self.premise(l.span, met);
                let holds = !met || part(self, env, r)?;
                env.truncate(mark);
                Ok(holds)
            }
        }
    }

    pub(crate) fn arith(&mut self, op: BinOp, a: Value, b: Value, span: Span) -> Halted<Value> {
        use Value::Int;
        let int = |r: Option<i128>| r.map(Int).ok_or_else(|| overflow(span));
        match (op, &a, &b) {
            (BinOp::Add, Int(x), Int(y)) => int(x.checked_add(*y)),
            (BinOp::Sub, Int(x), Int(y)) => int(x.checked_sub(*y)),
            (BinOp::Mul, Int(x), Int(y)) => int(x.checked_mul(*y)),
            (BinOp::Div, Int(_), Int(_)) => {
                Err(Diag::error("E-OPEN", span, "`/` on Int is an open choice: say how to round")
                    .with_alternative("rounds down", Vec::new())
                    .with_alternative("truncates toward zero", Vec::new())
                    .with_note("write `a.div(b, floor)` or `a.div(b, trunc)`")
                    .into())
            }
            (BinOp::Mod, Int(_), Int(0)) => Err(Halt::fail("DivByZero")),
            (BinOp::Mod, Int(x), Int(y)) => {
                int(x.checked_rem_euclid(*y).map(|m| if *y < 0 && m != 0 { m + y } else { m }))
            }
            (BinOp::Pow, Int(x), Int(y)) if *y >= 0 => int(u32::try_from(*y).ok().and_then(|e| x.checked_pow(e))),
            (BinOp::Band | BinOp::Bor | BinOp::Bxor | BinOp::Shl | BinOp::Shr, Int(x), Int(y))
                if *x >= 0 && *y >= 0 =>
            {
                match op {
                    BinOp::Band => Ok(Int(x & y)),
                    BinOp::Bor => Ok(Int(x | y)),
                    BinOp::Bxor => Ok(Int(x ^ y)),
                    BinOp::Shl => int(u32::try_from(*y).ok().and_then(|s| x.checked_shl(s)).filter(|v| v >> y == *x)),
                    _ => Ok(Int(u32::try_from(*y).ok().and_then(|s| x.checked_shr(s)).unwrap_or(0))),
                }
            }
            (BinOp::Add, Value::List(x), Value::List(y)) => {
                let mut all = x.clone();
                all.extend(y.iter().cloned());
                Ok(Value::List(all))
            }
            (BinOp::Add, Value::Bytes(x), Value::Bytes(y)) => Ok(Value::Bytes([&**x, &**y].concat().into())),
            (BinOp::Add, Value::Set(x), Value::Set(y)) => Ok(Value::Set(Rc::new(x.union(y).cloned().collect()))),
            (BinOp::Sub, Value::Set(x), Value::Set(y)) => Ok(Value::Set(Rc::new(x.difference(y).cloned().collect()))),
            (BinOp::Add, Value::Text(_), Value::Text(_)) => {
                Err(Diag::error("E-TYPE-MISMATCH", span, "`+` does not join Text").with_note("write \"{a}{b}\"").into())
            }
            (BinOp::Add, Value::Date(d), Int(n)) => date(d.days().checked_add(*n), span),
            (BinOp::Sub, Value::Date(d), Int(n)) => date(d.days().checked_sub(*n), span),
            (BinOp::Sub, Value::Date(d), Value::Date(from)) => Ok(Int(d.days() - from.days())),
            _ if a.is_measure() || b.is_measure() => self.measures(op, a, b, span),
            _ => Err(self.does_not_apply(op, &a, &b, span)),
        }
    }

    pub(super) fn does_not_apply(&self, op: BinOp, a: &Value, b: &Value, span: Span) -> Halt {
        let what = format!("`{op:?}` does not apply to {} and {}", show(self.prog, a), show(self.prog, b));
        Diag::error("E-CLAIM", span, what).into()
    }

    pub(super) fn not_one_kind(&self, a: &Value, b: &Value, span: Span) -> Halt {
        let what =
            format!("`<` compares numbers, Text or Bytes, not {} and {}", show(self.prog, a), show(self.prog, b));
        Diag::error("E-TYPE-MISMATCH", span, what).into()
    }

    /// `a op b op c`: every link must hold; stops at the first that does not.
    /// `see` is told of each link that was asked: its sign, its sides, whether it holds.
    pub(super) fn compare(
        &mut self,
        env: &mut Env,
        first: &Expr,
        rest: &[(CmpOp, Expr)],
        mut see: impl FnMut(CmpOp, (Span, &Value), (Span, &Value), bool),
    ) -> Halted<Value> {
        let open = self.open_readings();
        let mut left = match self.glance(env, first) {
            Some(left) => {
                // Most are of two sides, both to be looked at.
                if let [(op, e)] = rest
                    && let Some(right) = self.glance(env, e)
                {
                    let holds = self.link(*op, &left, &right, e.span)?;
                    see(*op, (first.span, &left), (e.span, &right), holds);
                    return Ok(Value::Bool(holds));
                }
                left.into_owned()
            }
            None => self.eval(env, first)?,
        };
        let mut at = first.span;
        for (op, e) in rest {
            let right = self.eval(env, e)?;
            let holds = self.link(*op, &left, &right, e.span)?;
            if let (Some(open), [_]) = (open, rest) {
                self.compares_with_the_clock((first, &left), (e, &right), open);
            }
            see(*op, (at, &left), (e.span, &right), holds);
            if !holds {
                return Ok(Value::Bool(false));
            }
            (left, at) = (right, e.span);
        }
        Ok(Value::Bool(true))
    }

    /// Whether a link of a comparison holds. `span` is that of its right side.
    fn link(&self, op: CmpOp, left: &Value, right: &Value, span: Span) -> Halted<bool> {
        let holds = self.compare_one(op, left, right, span)?;
        self.watch.iter().for_each(|w| w.part(span, holds));
        Ok(holds)
    }

    pub(crate) fn compare_one(&self, op: CmpOp, a: &Value, b: &Value, span: Span) -> Halted<bool> {
        match op {
            CmpOp::Eq | CmpOp::Ne => {
                self.need_comparable(a, span)?;
                self.need_comparable(b, span)?;
                Ok((a == b) == (op == CmpOp::Eq))
            }
            CmpOp::In => self.contains(b, a, span),
            _ => {
                let ord = match (a, b) {
                    (Value::Int(x), Value::Int(y)) => {
                        self.watch.iter().for_each(|w| w.compared(op, *x, *y, span));
                        x.cmp(y)
                    }
                    (Value::Text(x), Value::Text(y)) => x.cmp(y),
                    (Value::Bytes(x), Value::Bytes(y)) => x.cmp(y),
                    (Value::Date(x), Value::Date(y)) => x.cmp(y),
                    _ if a.is_measure() || b.is_measure() => self.order(a, b, span)?,
                    _ => return Err(self.not_one_kind(a, b, span)),
                };
                Ok(match op {
                    CmpOp::Lt => ord.is_lt(),
                    CmpOp::Le => ord.is_le(),
                    CmpOp::Gt => ord.is_gt(),
                    _ => ord.is_ge(),
                })
            }
        }
    }

    /// `x in c`.
    pub(crate) fn contains(&self, c: &Value, x: &Value, span: Span) -> Halted<bool> {
        match c {
            Value::List(xs) => Ok(xs.contains(x)),
            Value::Set(xs) => Ok(xs.contains(x)),
            Value::Map(m) => Ok(m.contains_key(x)),
            Value::Range(r) => Ok(r.holds(x)),
            Value::Text(t) => match x {
                Value::Text(s) => Ok(t.contains(&**s)),
                _ => Err(runtime(span, "`in` on Text looks for Text")),
            },
            _ => Err(Diag::error(
                "E-TYPE-MISMATCH",
                span,
                format!("`in` needs a collection, found {}", show(self.prog, c)),
            )
            .into()),
        }
    }

    /// `c[k]`: fails `Missing` when absent.
    pub(crate) fn index(&mut self, c: &Value, k: &Value, span: Span) -> Halted<Value> {
        let found = self.entry(c, k, span);
        if let Err(Halt::Fail(_)) = &found {
            self.missed = Some(Missed { at: span, key: k.clone() });
        }
        found
    }

    fn entry(&mut self, c: &Value, k: &Value, span: Span) -> Halted<Value> {
        match (c, k) {
            (Value::Map(m), _) => m.get(k).cloned().ok_or_else(Halt::missing),
            (Value::List(xs), Value::Int(i) | Value::Word(_, i)) => {
                usize::try_from(*i).ok().and_then(|i| xs.get(i)).cloned().ok_or_else(Halt::missing)
            }
            (Value::Bytes(b), Value::Int(i) | Value::Word(_, i)) => {
                let byte = usize::try_from(*i).ok().and_then(|i| b.get(i)).ok_or_else(Halt::missing)?;
                Ok(Value::Word(Word::U8, i128::from(*byte)))
            }
            (Value::Array(xs), Value::Int(i) | Value::Word(_, i)) => {
                place_of(*i, xs.len()).and_then(|i| xs.get(i)).cloned().ok_or_else(|| outside(*i, xs.len(), span))
            }
            (Value::Text(_), _) => {
                Err(Diag::error("E-TYPE-MISMATCH", span, "Text has no index").with_note("use `take` and `drop`").into())
            }
            _ => Err(Diag::error("E-TYPE-MISMATCH", span, format!("{} has no index", show(self.prog, c))).into()),
        }
    }
}

/// The place `i` in something of this size.
pub(super) fn place_of(i: i128, size: usize) -> Option<usize> {
    usize::try_from(i).ok().filter(|i| *i < size)
}

/// An index of an array is an obligation: one outside is no failure that somebody handles.
pub(super) fn outside(i: i128, size: usize, span: Span) -> Halt {
    Diag::error("E-CLAIM", span, format!("the index {i} is outside of an array of {size}"))
        .with_expected(format!("0..<{size}"), i.to_string())
        .into()
}
