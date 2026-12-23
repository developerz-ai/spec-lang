//! `Float`: IEEE binary64 with one NaN and one zero, in a total order. Arithmetic is Rust's: rounded to the nearest, a
//! half to the even one, never fused.

use super::rounding::Rounding;
use super::wide::Wide;
use super::{Int, R, Show, budget, fail, overflow, stop};
use std::cmp::Ordering;
use std::ops::{Add, Div, Mul, Neg, Sub};

/// Made by [`Float::new`] only, which keeps one NaN and no negative zero: equal values have equal bits.
#[derive(Clone, Copy, Debug)]
pub struct Float(f64);

impl Float {
    pub const fn new(x: f64) -> Float {
        if x.is_nan() {
            Float(f64::from_bits(0x7ff8_0000_0000_0000))
        } else if x == 0.0 {
            Float(0.0)
        } else {
            Float(x)
        }
    }

    pub fn get(self) -> f64 {
        self.0
    }

    /// The nearest to the exact `a / b`. `b == 0` gives `inf`, `-inf` or NaN by the sign of `a`.
    pub fn ratio(a: Int, b: Int) -> Float {
        if a == 0 || b == 0 {
            return Float::new(a.signum() as f64 / b.unsigned_abs() as f64);
        }
        let (x, y) = (a.unsigned_abs(), b.unsigned_abs());
        // With both moved up to bit 127 the quotient has 64 bits or 65: more than a Float keeps, so the last one can
        // stand for all that is left. Rust rounds what a `u128` has too many.
        let (quotient, left) = Wide::product(x << x.leading_zeros(), 1 << 64).over(y << y.leading_zeros());
        let quotient = quotient.narrow().unwrap_or_default() | u128::from(left != 0);
        let size = quotient as f64 * two_to(i64::from(y.leading_zeros()) - i64::from(x.leading_zeros()) - 64);
        Float::new(if (a < 0) == (b < 0) { size } else { -size })
    }

    pub fn abs(self) -> Float {
        Float(self.0.abs())
    }

    /// Of a negative number, NaN.
    pub fn sqrt(self) -> Float {
        Float::new(self.0.sqrt())
    }

    /// `1.0`, then `n` times multiplied by `self`; a negative `n` stops `E-CLAIM`.
    pub fn pow(self, n: Int) -> R<Float> {
        if n < 0 {
            return Err(stop("E-CLAIM", "`^` with a negative exponent"));
        }
        let mut power = Float(1.0);
        for _ in 0..n {
            budget::turn()?;
            power = power * self;
        }
        Ok(power)
    }

    /// The exact value, rounded; NaN and the infinities fail `NotFinite`.
    pub fn round(self, mode: Rounding) -> R<Int> {
        if !self.0.is_finite() {
            return Err(fail("NotFinite", Vec::new()));
        }
        let size = self.0.abs();
        if size >= two_to(127) {
            // `-2^127` is the one number of this size that fits.
            return if self.0 == -two_to(127) { Ok(Int::MIN) } else { Err(overflow()) };
        }
        // What is cut off, in quarters: only how it stands to a half counts.
        let rest = match size.fract().partial_cmp(&0.5) {
            _ if size.fract() == 0.0 => 0,
            Some(Ordering::Less) => 1,
            Some(Ordering::Equal) => 2,
            _ => 3,
        };
        mode.finish(self.0 < 0.0, size as u128, rest, 4)
    }

    /// Itself, unless it is NaN or without an end.
    pub fn finite(self) -> Option<Float> {
        self.0.is_finite().then_some(self)
    }

    /// `0.0` when empty; else `sum(first m) + sum(rest)`, `m` the largest power of two below the length.
    pub fn sum(xs: &[Float]) -> Float {
        match xs {
            [] => Float(0.0),
            [x] => *x,
            _ => {
                let (first, rest) = xs.split_at(xs.len().div_ceil(2).next_power_of_two());
                Float::sum(first) + Float::sum(rest)
            }
        }
    }
}

/// `2^n`, for an `n` between -1022 and 1023.
pub fn two_to(n: i64) -> f64 {
    f64::from_bits(((n + 1023) as u64) << 52)
}

impl Add for Float {
    type Output = Float;
    fn add(self, other: Float) -> Float {
        Float::new(self.0 + other.0)
    }
}

impl Sub for Float {
    type Output = Float;
    fn sub(self, other: Float) -> Float {
        Float::new(self.0 - other.0)
    }
}

impl Mul for Float {
    type Output = Float;
    fn mul(self, other: Float) -> Float {
        Float::new(self.0 * other.0)
    }
}

impl Div for Float {
    type Output = Float;
    fn div(self, other: Float) -> Float {
        Float::new(self.0 / other.0)
    }
}

impl Neg for Float {
    type Output = Float;
    fn neg(self) -> Float {
        Float::new(-self.0)
    }
}

impl PartialEq for Float {
    fn eq(&self, other: &Float) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Float {}

impl PartialOrd for Float {
    fn partial_cmp(&self, other: &Float) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// The one NaN is positive, so IEEE's total order puts it last.
impl Ord for Float {
    fn cmp(&self, other: &Float) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}

/// The fewest digits that read back, the nearest of those, the even one of two; written out from `0.000001` up to 21
/// digits before the point, else `1.5e-7`.
impl Show for Float {
    fn show(&self) -> String {
        if !self.0.is_finite() {
            return self.0.to_string().to_lowercase();
        }
        if self.0 == 0.0 {
            return "0.0".into();
        }
        let short = format!("{:e}", self.0.abs());
        // Of two decimals equally near Rust takes the upper one here, and the even one when it is told how many digits.
        let places = short.split('e').next().map_or(0, |digits| digits.len().saturating_sub(2));
        let near = format!("{:.places$e}", self.0.abs());
        let text = if near.parse() == Ok(self.0.abs()) { near } else { short };
        let sign = if self.0 < 0.0 { "-" } else { "" };
        let (digits, exponent) = text.split_once('e').unwrap_or((&text, "0"));
        let exponent: i32 = exponent.parse().unwrap_or(0);
        if !(-6..=20).contains(&exponent) {
            return format!("{sign}{text}");
        }
        let digits = digits.replace('.', "");
        let whole = usize::try_from(exponent + 1).unwrap_or(0);
        if whole == 0 {
            return format!("{sign}0.{}{digits}", "0".repeat(exponent.unsigned_abs() as usize - 1));
        }
        let digits = format!("{digits:0<whole$}");
        let (before, after) = digits.split_at(whole);
        format!("{sign}{before}.{}", if after.is_empty() { "0" } else { after })
    }
}
