//! Exact fractions: the value of a literal, and of a `Decimal` nobody rounded.

use super::ArithError;
use super::rounding::{Rest, Rounding, signed};
use super::wide::{Wide, gcd};
use std::cmp::Ordering;

/// An exact fraction, reduced, its denominator above 0: equal values are equal fields. Ordered by value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ratio {
    num: i128,
    den: i128,
}

/// More powers of ten than this never cancel against a number and a factor of 128 bits each.
const MOST_TENS: u32 = 114;

#[expect(clippy::should_implement_trait, reason = "an operator cannot refuse")]
impl Ratio {
    pub const ZERO: Ratio = Ratio { num: 0, den: 1 };
    pub const ONE: Ratio = Ratio { num: 1, den: 1 };

    pub fn new(num: i128, den: i128) -> Result<Ratio, ArithError> {
        if den == 0 {
            return Err(ArithError::DivByZero);
        }
        product((num < 0) != (den < 0), &mut [num.unsigned_abs()], &mut [den.unsigned_abs()])
    }

    /// `mant / 10^scale * factor`.
    pub(super) fn decimal(mant: i128, scale: i32, factor: Ratio) -> Result<Ratio, ArithError> {
        if mant == 0 {
            return Ok(Ratio::ZERO);
        }
        let tens = scale.unsigned_abs();
        if tens > MOST_TENS {
            return Err(ArithError::TooLarge);
        }
        let [a, b, c] = [tens.min(38), tens.saturating_sub(38).min(38), tens.saturating_sub(76)].map(|n| 10u128.pow(n));
        let (num, den) = (factor.num.unsigned_abs(), factor.den.unsigned_abs());
        let (mut over, mut under) = ([mant.unsigned_abs(), num, 1, 1, 1], [den, 1, 1, 1]);
        if scale < 0 {
            over[2..].copy_from_slice(&[a, b, c]);
        } else {
            under[1..].copy_from_slice(&[a, b, c]);
        }
        product((mant < 0) != (factor.num < 0), &mut over, &mut under)
    }

    pub fn num(self) -> i128 {
        self.num
    }

    /// Above 0.
    pub fn den(self) -> i128 {
        self.den
    }

    pub fn add(self, other: Ratio) -> Result<Ratio, ArithError> {
        self.sum(other, other.num < 0)
    }

    pub fn sub(self, other: Ratio) -> Result<Ratio, ArithError> {
        self.sum(other, other.num > 0)
    }

    pub fn mul(self, other: Ratio) -> Result<Ratio, ArithError> {
        product(
            (self.num < 0) != (other.num < 0),
            &mut [self.num.unsigned_abs(), other.num.unsigned_abs()],
            &mut [self.den.unsigned_abs(), other.den.unsigned_abs()],
        )
    }

    pub fn div(self, other: Ratio) -> Result<Ratio, ArithError> {
        if other.num == 0 {
            return Err(ArithError::DivByZero);
        }
        product(
            (self.num < 0) != (other.num < 0),
            &mut [self.num.unsigned_abs(), other.den.unsigned_abs()],
            &mut [self.den.unsigned_abs(), other.num.unsigned_abs()],
        )
    }

    /// `self * self * ..`, `n` times; 1 when `n` is 0.
    pub fn pow(self, n: u128) -> Result<Ratio, ArithError> {
        let (mut left, mut square, mut power) = (n, self, Ratio::ONE);
        loop {
            if left % 2 == 1 {
                power = power.mul(square)?;
            }
            left /= 2;
            if left == 0 {
                return Ok(power);
            }
            // A square that is taken is a factor of the answer: too large here is too large there.
            square = square.mul(square)?;
        }
    }

    /// The value a decimal with `scale` digits has nearest to it, as `mode` says.
    pub fn rounded(self, scale: u32, mode: Rounding) -> Result<Ratio, ArithError> {
        Ratio::decimal(self.round(scale, mode)?, i32::try_from(scale).map_err(|_| ArithError::TooLarge)?, Ratio::ONE)
    }

    /// As source writes it: with all `scale` digits after the point, `19.90`; without a scale with as many as it has,
    /// `1.075`, or as a fraction where they do not end, `1/3`.
    pub fn text(self, scale: Option<u32>) -> String {
        let Some(places) = scale.or_else(|| self.places()) else { return format!("{}/{}", self.num, self.den) };
        let den = self.den.unsigned_abs();
        let size = self.num.unsigned_abs();
        let mut text = format!("{}{}", if self.num < 0 { "-" } else { "" }, size / den);
        let mut rest = size % den;
        for place in 0..places {
            let (digit, left) = Wide::product(rest, 10).div_rem(den);
            text.push_str(if place == 0 { "." } else { "" });
            text.push_str(&digit.narrow().unwrap_or_default().to_string());
            rest = left;
        }
        text
    }

    /// How many digits after the point it has, `None` where they do not end.
    fn places(self) -> Option<u32> {
        let mut left = self.den;
        let mut count = |prime: i128| {
            let mut n = 0;
            while left % prime == 0 {
                left /= prime;
                n += 1;
            }
            n
        };
        let places = count(2).max(count(5));
        (left == 1).then_some(places)
    }

    /// `self * 10^scale`, rounded: how many units of the last digit a decimal with `scale` digits has.
    pub fn round(self, scale: u32, mode: Rounding) -> Result<i128, ArithError> {
        let (whole, rest) = self.units(scale)?;
        mode.finish(self.num < 0, whole, rest)
    }

    /// `self * 10^scale` where that is a whole number, else [`ArithError::Inexact`].
    pub fn exactly(self, scale: u32) -> Result<i128, ArithError> {
        if scale == 0 && self.den == 1 {
            return Ok(self.num);
        }
        match self.units(scale)? {
            (whole, Rest::Nothing) => signed(self.num < 0, whole),
            _ => Err(ArithError::Inexact),
        }
    }

    /// The size of `self * 10^scale`: its whole part, and the rest against a half.
    fn units(self, scale: u32) -> Result<(u128, Rest), ArithError> {
        if self.num == 0 {
            return Ok((0, Rest::Nothing));
        }
        // 10^77 is past 255 bits, and a denominator takes less than 127 of them away.
        if scale > 76 {
            return Err(ArithError::TooLarge);
        }
        let near = Wide::product(self.num.unsigned_abs(), 10u128.pow(scale.min(38)));
        let top = near.times(10u128.pow(scale.saturating_sub(38))).ok_or(ArithError::TooLarge)?;
        let den = self.den.unsigned_abs();
        let (whole, rem) = top.div_rem(den);
        Ok((whole.narrow().ok_or(ArithError::TooLarge)?, Rest::of(rem, den)))
    }

    /// `self` and `other`, the second with the sign it is given.
    ///
    /// Knuth, The Art of Computer Programming 4.5.1: with `g` the common divisor of the denominators, all that can
    /// still cancel is a divisor of `g`.
    fn sum(self, other: Ratio, other_negative: bool) -> Result<Ratio, ArithError> {
        let (b, d) = (self.den.unsigned_abs(), other.den.unsigned_abs());
        let g = gcd(b, d);
        let x = Wide::product(self.num.unsigned_abs(), d / g);
        let y = Wide::product(other.num.unsigned_abs(), b / g);
        let negative = if x >= y { self.num < 0 } else { other_negative };
        let top = if (self.num < 0) == other_negative { x.plus(y) } else { Some(x.abs_diff(y)) };
        let top = top.ok_or(ArithError::TooLarge)?;
        let cancel = gcd(top.div_rem(g).1, g);
        let size = top.div_rem(cancel).0.narrow().ok_or(ArithError::TooLarge)?;
        let den = (b / g).checked_mul(d / cancel).ok_or(ArithError::TooLarge)?;
        Ok(Ratio { num: signed(negative, size)?, den: signed(false, den)? })
    }
}

/// The product of `over` divided by the product of `under`, which has no 0. Everything that cancels does so before
/// the first multiplication, so an overflow is one of the answer.
fn product(negative: bool, over: &mut [u128], under: &mut [u128]) -> Result<Ratio, ArithError> {
    if over.contains(&0) {
        return Ok(Ratio::ZERO);
    }
    for n in over.iter_mut() {
        for d in under.iter_mut() {
            let g = gcd(*n, *d);
            *n /= g;
            *d /= g;
        }
    }
    let all =
        |factors: &[u128]| factors.iter().try_fold(1u128, |all, f| all.checked_mul(*f)).ok_or(ArithError::TooLarge);
    Ok(Ratio { num: signed(negative, all(over)?)?, den: signed(false, all(under)?)? })
}

impl From<i128> for Ratio {
    fn from(n: i128) -> Ratio {
        Ratio { num: n, den: 1 }
    }
}

impl Ord for Ratio {
    fn cmp(&self, other: &Ratio) -> Ordering {
        if self.den == other.den {
            return self.num.cmp(&other.num);
        }
        let left = Wide::product(self.num.unsigned_abs(), other.den.unsigned_abs());
        let right = Wide::product(other.num.unsigned_abs(), self.den.unsigned_abs());
        match (self.num < 0, other.num < 0) {
            (false, false) => left.cmp(&right),
            (true, true) => right.cmp(&left),
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
        }
    }
}

impl PartialOrd for Ratio {
    fn partial_cmp(&self, other: &Ratio) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
