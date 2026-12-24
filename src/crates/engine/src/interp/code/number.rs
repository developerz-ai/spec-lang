//! Whole numbers and what is asked of them.

use super::make::{Held, Made, Maker};
use super::{Op, Ran, Stop};
use crate::interp::Interp;
use spec_lang_ir::{BinOp, CmpOp, Expr};
use std::cmp::Ordering;

/// A whole number: most are written there, or stand in a local.
pub(super) enum Num {
    Is(i128),
    Slot(usize),
    Op(Op<i128>),
}

impl Num {
    pub(super) fn op(self) -> Op<i128> {
        match self {
            Num::Is(n) => Box::new(move |_| Ok(n)),
            Num::Slot(slot) => Box::new(move |it| it.whole(slot)),
            Num::Op(op) => op,
        }
    }

    /// `of` this one and `other`, this one first.
    pub(super) fn with<T: 'static>(self, other: Num, of: impl Fn(i128, i128) -> Ran<T> + 'static) -> Op<T> {
        match (self, other) {
            (Num::Slot(a), Num::Slot(b)) => Box::new(move |it| of(it.whole(a)?, it.whole(b)?)),
            (Num::Slot(a), Num::Is(b)) => Box::new(move |it| of(it.whole(a)?, b)),
            (Num::Op(a), Num::Is(b)) => Box::new(move |it| of(a(it)?, b)),
            (Num::Op(a), Num::Slot(b)) => Box::new(move |it| of(a(it)?, it.whole(b)?)),
            (a, b) => {
                let (a, b) = (a.op(), b.op());
                Box::new(move |it| {
                    let a = a(it)?;
                    of(a, b(it)?)
                })
            }
        }
    }
}

fn some<T>(v: Option<T>) -> Ran<T> {
    v.ok_or(Stop::Trouble)
}

pub(super) fn holds(op: CmpOp, order: Ordering) -> bool {
    match op {
        CmpOp::Lt => order.is_lt(),
        CmpOp::Le => order.is_le(),
        CmpOp::Gt => order.is_gt(),
        CmpOp::Ge => order.is_ge(),
        CmpOp::Eq => order.is_eq(),
        CmpOp::Ne | CmpOp::In => order.is_ne(),
    }
}

/// Whether two whole numbers compare so.
pub(super) fn compared(op: CmpOp, a: Num, b: Num) -> Op<bool> {
    match op {
        CmpOp::Lt => a.with(b, |a, b| Ok(a < b)),
        CmpOp::Le => a.with(b, |a, b| Ok(a <= b)),
        CmpOp::Eq => a.with(b, |a, b| Ok(a == b)),
        _ => a.with(b, move |a, b| Ok(holds(op, a.cmp(&b)))),
    }
}

impl<'p> Maker<'p> {
    /// The whole number that `e` gives.
    pub(super) fn whole(&mut self, e: &'p Expr) -> Num {
        match self.expr(e) {
            Made::Int(n) => n,
            other => Num::Op(i128::op(other)),
        }
    }

    /// `l op r` of two whole numbers, as [`crate::eval`] has it.
    pub(super) fn arith(&mut self, op: BinOp, l: &'p Expr, r: &'p Expr) -> Num {
        let (a, b) = (self.whole(l), self.whole(r));
        // No divisor is 0 that is written as another number.
        let may_fail = op == BinOp::Mod && !matches!(b, Num::Is(n) if n != 0);
        let steps = if may_fail { self.owes_all() } else { 0 };
        let shift = |n: i128| u32::try_from(n).ok();
        Num::Op(match op {
            BinOp::Add => a.with(b, |a, b| some(a.checked_add(b))),
            BinOp::Sub => a.with(b, |a, b| some(a.checked_sub(b))),
            BinOp::Mul => a.with(b, |a, b| some(a.checked_mul(b))),
            BinOp::Mod if !may_fail => a.with(b, |a, b| some(modulo(a, b))),
            BinOp::Mod => {
                let (a, b) = (a.op(), b.op());
                Box::new(move |it: &mut Interp<'_>| {
                    let (a, b) = (a(it)?, b(it)?);
                    it.charge(steps)?;
                    if b == 0 { Err(by_zero()) } else { some(modulo(a, b)) }
                })
            }
            BinOp::Pow => a.with(b, move |a, b| some(shift(b).and_then(|b| a.checked_pow(b)))),
            BinOp::Band => a.with(b, |a, b| some(bits(a, b).map(|()| a & b))),
            BinOp::Bor => a.with(b, |a, b| some(bits(a, b).map(|()| a | b))),
            BinOp::Bxor => a.with(b, |a, b| some(bits(a, b).map(|()| a ^ b))),
            BinOp::Shl => a.with(b, move |a, b| {
                let shifted = bits(a, b).and_then(|()| a.checked_shl(shift(b)?)).filter(|v| v >> b == a);
                some(shifted)
            }),
            BinOp::Shr => {
                a.with(b, move |a, b| some(bits(a, b).map(|()| shift(b).and_then(|b| a.checked_shr(b)).unwrap_or(0))))
            }
            BinOp::Div | BinOp::And | BinOp::Or | BinOp::Implies => Box::new(|_| Err(Stop::Trouble)),
        })
    }
}

/// The operators on bits are for numbers that are not negative.
fn bits(a: i128, b: i128) -> Option<()> {
    (a >= 0 && b >= 0).then_some(())
}

/// The remainder that has the sign of the divisor.
fn modulo(a: i128, b: i128) -> Option<i128> {
    a.checked_rem_euclid(b).map(|m| if b < 0 && m != 0 { m + b } else { m })
}

fn by_zero() -> Stop {
    match crate::error::Halt::fail("DivByZero") {
        crate::error::Halt::Fail(f) => Stop::Fail(f),
        _ => Stop::Trouble,
    }
}
