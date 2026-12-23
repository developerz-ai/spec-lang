//! Whole numbers known at build: the `n` of `Array[T, n]` and the bounds of `Text[1..=n]`.

use crate::num::{ArithError, Rounding};

/// The most items of an array. A world is copied for each step of a trace, its arrays with it.
pub const MOST_ITEMS: i128 = 1 << 20;

/// A literal, a generic parameter, or arithmetic on them.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Size {
    Is(i128),
    /// The generic parameter of the declaration at this index.
    Param(u32),
    Op(SizeOp, Box<Size>, Box<Size>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SizeOp {
    Add,
    Sub,
    Mul,
    Mod,
    Pow,
    Shl,
    Min,
    Max,
    Div(Rounding),
}

impl SizeOp {
    /// As the operator of `Int` in an expression: an exact answer or none.
    pub fn apply(self, a: i128, b: i128) -> Result<i128, ArithError> {
        let count = |n: i128| u32::try_from(n).map_err(|_| ArithError::TooLarge);
        let answer = match self {
            SizeOp::Add => a.checked_add(b),
            SizeOp::Sub => a.checked_sub(b),
            SizeOp::Mul => a.checked_mul(b),
            SizeOp::Mod if b == 0 => return Err(ArithError::DivByZero),
            // The sign of the divisor.
            SizeOp::Mod => a.checked_rem_euclid(b).map(|m| if b < 0 && m != 0 { m + b } else { m }),
            SizeOp::Pow => a.checked_pow(count(b)?),
            SizeOp::Shl => 2_i128.checked_pow(count(b)?).and_then(|f| a.checked_mul(f)),
            SizeOp::Min => Some(a.min(b)),
            SizeOp::Max => Some(a.max(b)),
            SizeOp::Div(mode) => return mode.div(a, b),
        };
        answer.ok_or(ArithError::TooLarge)
    }
}

impl Size {
    /// `a op b`, computed when both are known and it has an answer.
    pub fn op(op: SizeOp, a: Size, b: Size) -> Size {
        match (&a, &b) {
            (Size::Is(x), Size::Is(y)) => match op.apply(*x, *y) {
                Ok(n) => Size::Is(n),
                Err(_) => Size::Op(op, Box::new(a), Box::new(b)),
            },
            _ => Size::Op(op, Box::new(a), Box::new(b)),
        }
    }

    /// The number, when it is known.
    pub fn known(&self) -> Option<i128> {
        match self {
            Size::Is(n) => Some(*n),
            Size::Param(_) | Size::Op(..) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic_on_sizes_is_that_of_int() {
        let cases = [
            (SizeOp::Add, 2, 3, 5),
            (SizeOp::Sub, 2, 3, -1),
            (SizeOp::Mul, -2, 3, -6),
            (SizeOp::Mod, -7, 3, 2),
            (SizeOp::Mod, 7, -3, -2),
            (SizeOp::Pow, 2, 10, 1024),
            (SizeOp::Shl, 1, 12, 4096),
            (SizeOp::Min, 4, 5, 4),
            (SizeOp::Max, 4, 5, 5),
            (SizeOp::Div(Rounding::Ceil), 9, 8, 2),
        ];
        for (op, a, b, want) in cases {
            assert_eq!(op.apply(a, b), Ok(want), "{op:?} {a} {b}");
        }
        assert_eq!(SizeOp::Mod.apply(1, 0), Err(ArithError::DivByZero));
        assert_eq!(SizeOp::Div(Rounding::Floor).apply(1, 0), Err(ArithError::DivByZero));
        assert_eq!(SizeOp::Shl.apply(3, 126), Err(ArithError::TooLarge));
        assert_eq!(SizeOp::Pow.apply(2, -1), Err(ArithError::TooLarge));
    }

    #[test]
    fn a_size_without_an_answer_stays_as_it_is_written() {
        let zero = |op| Size::op(op, Size::Is(4), Size::Is(0));
        assert_eq!(zero(SizeOp::Add), Size::Is(4));
        assert_eq!(zero(SizeOp::Mod).known(), None);
        assert_eq!(Size::op(SizeOp::Mul, Size::Param(0), Size::Is(2)).known(), None);
    }
}
