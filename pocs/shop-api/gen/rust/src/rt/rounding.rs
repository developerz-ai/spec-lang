//! The six ways from an exact number to a whole one.

use super::{Int, R, Show, fail, overflow};

/// To minus infinity, to plus infinity, to zero, from zero, to the nearest with a half to the even one, to the nearest
/// with a half from zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rounding {
    Floor,
    Ceil,
    Trunc,
    Away,
    HalfEven,
    HalfAway,
}

impl Rounding {
    /// The number of this sign and the size `whole + rest / of`, where `rest < of`.
    pub fn finish(self, negative: bool, whole: u128, rest: u128, of: u128) -> R<Int> {
        let half = rest.cmp(&(of - rest));
        let up = match self {
            _ if rest == 0 => false,
            Rounding::Floor => negative,
            Rounding::Ceil => !negative,
            Rounding::Trunc => false,
            Rounding::Away => true,
            Rounding::HalfEven => half.is_gt() || half.is_eq() && !whole.is_multiple_of(2),
            Rounding::HalfAway => half.is_ge(),
        };
        signed(negative, whole.checked_add(u128::from(up)).ok_or_else(overflow)?)
    }
}

impl Show for Rounding {
    fn show(&self) -> String {
        let name = match self {
            Rounding::Floor => "floor",
            Rounding::Ceil => "ceil",
            Rounding::Trunc => "trunc",
            Rounding::Away => "away",
            Rounding::HalfEven => "half_even",
            Rounding::HalfAway => "half_away",
        };
        name.into()
    }
}

/// The number of this sign and size.
pub fn signed(negative: bool, size: u128) -> R<Int> {
    let n = if negative { (0 as Int).checked_sub_unsigned(size) } else { Int::try_from(size).ok() };
    n.ok_or_else(overflow)
}

/// The exact quotient `a / b`, rounded; divisor 0 fails `DivByZero`.
pub fn div(a: Int, b: Int, mode: Rounding) -> R<Int> {
    if b == 0 {
        return Err(fail("DivByZero", Vec::new()));
    }
    let (x, y) = (a.unsigned_abs(), b.unsigned_abs());
    mode.finish((a < 0) != (b < 0), x / y, x % y, y)
}
