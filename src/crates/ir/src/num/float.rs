//! `Float`: IEEE binary64 with one NaN and one zero, in a total order.
//!
//! # The text of a `Float`
//!
//! One text for each value, the same from every backend, read back to the same bits by [`F64::parse`]:
//!
//! 1. `nan`, `inf`, `-inf`. Zero is `0.0`. A negative number is `-` and the text of its size.
//! 2. **Digits.** Of all decimals that read as the value (to the nearest `Float`, a half to the even one), those with
//!    the fewest digits; of these the nearest to the value; of two equally near the one with the even last digit.
//!    They are `d1 d2 ... dk`, neither `d1` nor `dk` is 0, and the value is `d1.d2...dk * 10^e`.
//! 3. **Written out** when `-6 <= e <= 20`, with at least one digit on each side of the point: `0.000001`, `0.1`,
//!    `1.0`, `1200.0`, `100000000000000000000.0`.
//! 4. **With an exponent** otherwise: `d1`, then `.d2...dk` if `k > 1`, then `e` and `e` in decimal, with no `+`:
//!    `1e21`, `1.5e-7`, `5e-324`, `1.7976931348623157e308`. Each is a literal of the language.
//!
//! The digits of step 2 are those of ECMAScript's `Number::toString`, Ruby's `Float#to_s` and C++'s `std::to_chars`;
//! only the layout differs. Rust's `{}` and `{:e}` give the upper of two equally near decimals, also an odd one:
//! `1125899906842624.25` is `1125899906842624.2` here and there `...4.3`. [`even`] puts that right, and so must a
//! Rust runtime.

use super::rounding::{Rest, Rounding};
use super::wide::Wide;
use super::{ArithError, Ratio};
use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};

/// binary64 in the language's order: NaN equals itself and comes last, `-0.0 == 0.0`. [`F64::new`] keeps one NaN and
/// no negative zero, so equal values have equal bits.
#[derive(Clone, Copy, Debug)]
pub struct F64(f64);

/// The bits of the one NaN.
const NAN: u64 = 0x7ff8_0000_0000_0000;
/// The bits of a significand that are stored; the one above them is implied.
const STORED: u32 = f64::MANTISSA_DIGITS - 1;

impl F64 {
    pub fn new(x: f64) -> F64 {
        if x.is_nan() {
            F64(f64::from_bits(NAN))
        } else if x == 0.0 {
            F64(0.0)
        } else {
            F64(x)
        }
    }

    pub fn get(self) -> f64 {
        self.0
    }

    /// The `Float` nearest to the exact `a / b`, a half to the even one. `b == 0` gives `inf`, `-inf` or NaN by the
    /// sign of `a`.
    pub fn ratio(a: i128, b: i128) -> F64 {
        if a == 0 || b == 0 {
            return F64::new(a.signum() as f64 / b.unsigned_abs() as f64);
        }
        let (x, y) = (a.unsigned_abs(), b.unsigned_abs());
        // With both moved up to bit 127 their quotient is between 1/2 and 2: 64 more bits hold every one that counts.
        let (up_x, up_y) = (x.leading_zeros(), y.leading_zeros());
        let (quotient, rem) = Wide::product(x << up_x, 1 << 64).div_rem(y << up_y);
        // Below 2^65: it is there.
        let quotient = quotient.narrow().unwrap_or(u128::MAX);
        let cut = u128::BITS - quotient.leading_zeros() - f64::MANTISSA_DIGITS;
        let rest = Rest::of(quotient % (1 << cut), 1 << cut);
        // The remainder is less than any bit of the quotient: all it can do is break a tie.
        let rest = if rest == Rest::Half && rem != 0 { Rest::AboveHalf } else { rest };
        let size = quotient >> cut;
        let size = size + u128::from(Rounding::HalfEven.up(false, size % 2 == 1, rest));
        let exponent = cut as i32 - 64 + up_y as i32 - up_x as i32;
        let size = size as f64 * power_of_two(exponent);
        F64::new(if (a < 0) == (b < 0) { size } else { -size })
    }

    /// The `Float` nearest to `mant / 10^scale`; infinite past the largest.
    pub(super) fn decimal(mant: i128, scale: i32) -> F64 {
        // The standard library reads every decimal to the nearest, a half to the even one.
        F64::new(format!("{mant}e{}", -i64::from(scale)).parse().unwrap_or(f64::NAN))
    }

    /// The sum over the fixed tree: `0.0` when empty, the only item, or `sum(first m) + sum(rest)` with `m` the
    /// largest power of two below the length.
    pub fn sum(xs: &[F64]) -> F64 {
        match xs {
            [] => F64::new(0.0),
            [x] => *x,
            _ => {
                let (first, rest) = xs.split_at(xs.len().div_ceil(2).next_power_of_two());
                F64::new(F64::sum(first).0 + F64::sum(rest).0)
            }
        }
    }

    /// The exact value: every finite one is a fraction, but not every one of 128 bits.
    pub fn exact(self) -> Result<Ratio, ArithError> {
        if !self.0.is_finite() {
            return Err(ArithError::NotFinite);
        }
        if self.0 == 0.0 {
            return Ok(Ratio::ZERO);
        }
        let (size, exponent) = parts(self.0.abs());
        // An even significand has a factor too many below the line.
        let shift = if exponent < 0 { size.trailing_zeros().min(exponent.unsigned_abs()) } else { 0 };
        // The sign goes first: `-2^127` fits, and its size does not.
        let size = i128::from(size >> shift);
        let size = Ratio::from(if self.0 < 0.0 { -size } else { size });
        let power = Ratio::from(2).pow((exponent.unsigned_abs() - shift).into())?;
        if exponent < 0 { size.div(power) } else { size.mul(power) }
    }

    /// The exact value, rounded to a whole number.
    pub fn round(self, mode: Rounding) -> Result<i128, ArithError> {
        if !self.0.is_finite() {
            return Err(ArithError::NotFinite);
        }
        let (size, exponent) = parts(self.0.abs());
        let size = u128::from(size);
        let (whole, rest) = match exponent {
            0.. if exponent.unsigned_abs() > size.leading_zeros() => return Err(ArithError::TooLarge),
            0.. => (size << exponent, Rest::Nothing),
            _ => {
                // A significand is below 2^53: past 64 places it is all cut off, and is below a half.
                let unit = 1 << exponent.unsigned_abs().min(64);
                (size / unit, Rest::of(size % unit, unit))
            }
        };
        mode.finish(self.0 < 0.0, whole, rest)
    }

    /// The value whose text this is. A text that [`fmt::Display`] does not write, as `1.50` or `1e+21`, is none.
    pub fn parse(text: &str) -> Option<F64> {
        let x = F64::new(text.parse().ok()?);
        (x.to_string() == text).then_some(x)
    }
}

/// `x` as a whole number times a power of two. `x` is finite and not negative.
fn parts(x: f64) -> (u64, i32) {
    let bits = x.to_bits();
    let (stored, exponent) = (bits & ((1 << STORED) - 1), (bits >> STORED) as i32);
    let implied = if exponent == 0 { 0 } else { 1 << STORED };
    (stored | implied, exponent.max(1) - (f64::MAX_EXP - 1) - STORED as i32)
}

/// `2^n`, for an `n` a normal `Float` has.
fn power_of_two(n: i32) -> f64 {
    f64::from_bits(((n + f64::MAX_EXP - 1) as u64) << STORED)
}

/// `digits / 10^places` is a shortest decimal of `x`, and none is nearer: of two equally near ones, the even one.
///
/// Two are equally near when `2x * 10^places` is a whole number, and odd. As `10^places` is `2^places * 5^places`,
/// that takes an `x` that is a whole number of `1 / 2^(places + 1)`. The other one may still not read as `x`: below a
/// power of two the next `Float` is nearer than above it.
fn even(x: f64, digits: u64, places: i32) -> u64 {
    if digits.is_multiple_of(2) || places < 0 {
        return digits;
    }
    let halves = x * power_of_two(places + 1);
    if halves.fract() != 0.0 {
        return digits;
    }
    let fives = 5u128.checked_pow(places.unsigned_abs());
    let other = match fives.and_then(|fives| fives.checked_mul(halves as u128)) {
        Some(double) if double == u128::from(digits) * 2 - 1 => digits - 1,
        Some(double) if double == u128::from(digits) * 2 + 1 => digits + 1,
        _ => return digits,
    };
    if format!("{other}e-{places}").parse() == Ok(x) { other } else { digits }
}

impl fmt::Display for F64 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let x = self.0.abs();
        if self.0.is_nan() {
            return f.write_str("nan");
        }
        if self.0 < 0.0 {
            f.write_str("-")?;
        }
        if x.is_infinite() {
            return f.write_str("inf");
        }
        let scientific = format!("{x:e}");
        let (digits, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
        let digits = digits.replace('.', "");
        let exponent: i32 = exponent.parse().map_err(|_| fmt::Error)?;
        let digits = even(x, digits.parse().map_err(|_| fmt::Error)?, digits.len() as i32 - 1 - exponent).to_string();
        let (first, more) = digits.split_at(1);
        let whole = usize::try_from(exponent + 1).unwrap_or(0);
        match exponent {
            -6..0 => write!(f, "0.{}{digits}", "0".repeat(exponent.unsigned_abs() as usize - 1)),
            0..=20 if digits.len() > whole => write!(f, "{}.{}", &digits[..whole], &digits[whole..]),
            0..=20 => write!(f, "{digits:0<whole$}.0"),
            _ if more.is_empty() => write!(f, "{first}e{exponent}"),
            _ => write!(f, "{first}.{more}e{exponent}"),
        }
    }
}

impl PartialEq for F64 {
    fn eq(&self, other: &F64) -> bool {
        self.0.to_bits() == other.0.to_bits()
    }
}

impl Eq for F64 {}

impl Ord for F64 {
    fn cmp(&self, other: &F64) -> Ordering {
        // The one NaN is positive, so the order of all bit patterns puts it last.
        self.0.total_cmp(&other.0)
    }
}

impl PartialOrd for F64 {
    fn partial_cmp(&self, other: &F64) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Hash for F64 {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.to_bits().hash(state);
    }
}
