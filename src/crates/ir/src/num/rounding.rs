//! The six roundings. Each is one decision, [`Rounding::up`], shared by whole numbers, fractions and floats.

use super::ArithError;
use std::cmp::Ordering;

/// How `div` and `round` choose. The order is the tag order of core's `type Rounding`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rounding {
    /// Down, to minus infinity.
    Floor,
    /// Up, to plus infinity.
    Ceil,
    /// To zero.
    Trunc,
    /// Away from zero, whatever the rest is.
    Away,
    /// To the nearest; a half to the even neighbour.
    HalfEven,
    /// To the nearest; a half away from zero.
    HalfAway,
}

/// What is cut off after the whole part, against a half.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Rest {
    Nothing,
    BelowHalf,
    Half,
    AboveHalf,
}

impl Rest {
    /// Of `rem / div`, where `rem < div`.
    pub fn of(rem: u128, div: u128) -> Rest {
        match rem.cmp(&(div - rem)) {
            _ if rem == 0 => Rest::Nothing,
            Ordering::Less => Rest::BelowHalf,
            Ordering::Equal => Rest::Half,
            Ordering::Greater => Rest::AboveHalf,
        }
    }
}

impl Rounding {
    pub const ALL: [Rounding; 6] =
        [Rounding::Floor, Rounding::Ceil, Rounding::Trunc, Rounding::Away, Rounding::HalfEven, Rounding::HalfAway];

    pub fn of_tag(tag: u32) -> Option<Rounding> {
        Rounding::ALL.get(usize::try_from(tag).ok()?).copied()
    }

    /// The exact quotient `a / b`, rounded.
    pub fn div(self, a: i128, b: i128) -> Result<i128, ArithError> {
        if b == 0 {
            return Err(ArithError::DivByZero);
        }
        let (x, y) = (a.unsigned_abs(), b.unsigned_abs());
        self.finish((a < 0) != (b < 0), x / y, Rest::of(x % y, y))
    }

    /// The number of this sign whose size is `whole` and `rest`, rounded.
    pub(super) fn finish(self, negative: bool, whole: u128, rest: Rest) -> Result<i128, ArithError> {
        let up = u128::from(self.up(negative, whole % 2 == 1, rest));
        signed(negative, whole.checked_add(up).ok_or(ArithError::TooLarge)?)
    }

    /// Whether the size of a number moves one up when `rest` is cut off it.
    pub(super) fn up(self, negative: bool, odd: bool, rest: Rest) -> bool {
        match self {
            _ if rest == Rest::Nothing => false,
            Rounding::Floor => negative,
            Rounding::Ceil => !negative,
            Rounding::Trunc => false,
            Rounding::Away => true,
            Rounding::HalfEven => rest == Rest::AboveHalf || rest == Rest::Half && odd,
            Rounding::HalfAway => rest != Rest::BelowHalf,
        }
    }
}

/// The number of this sign and size.
pub(super) fn signed(negative: bool, size: u128) -> Result<i128, ArithError> {
    let n = if negative { 0i128.checked_sub_unsigned(size) } else { i128::try_from(size).ok() };
    n.ok_or(ArithError::TooLarge)
}
