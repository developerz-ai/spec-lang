//! An exact fraction: a decimal nobody has rounded yet. Every answer is exact; one whose reduced parts do not fit in
//! 128 bits stops `E-RUNTIME`.

use super::rounding::{Rounding, signed};
use super::wide::Wide;
use super::{Int, R, Show, fail, overflow, stop};
use std::cmp::Ordering;

/// Reduced, `den` above 0, so equal values have equal fields. Ordered by value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Exact {
    num: Int,
    den: Int,
}

pub const ZERO: Exact = Exact { num: 0, den: 1 };
const ONE: Exact = Exact { num: 1, den: 1 };

fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// `n / 10^scale`.
pub fn of(n: Int, scale: u32) -> R<Exact> {
    if n == 0 {
        return Ok(ZERO);
    }
    // Ten is two times five: each cancels by itself.
    let mut num = n.unsigned_abs();
    let twos = num.trailing_zeros().min(scale);
    num >>= twos;
    let mut fives = scale;
    while fives > 0 && num.is_multiple_of(5) {
        (num, fives) = (num / 5, fives - 1);
    }
    let den = 5u128.checked_pow(fives).and_then(|d| d.checked_mul(1u128.checked_shl(scale - twos)?));
    Ok(Exact { num: signed(n < 0, num)?, den: signed(false, den.ok_or_else(overflow)?)? })
}

/// `n / d`; divisor 0 fails `DivByZero`.
pub fn ratio(n: Int, d: Int) -> R<Exact> {
    div(of(n, 0)?, of(d, 0)?)
}

/// `a` and `b`, the second with the sign it is given.
fn sum_signed(a: Exact, b: Exact, b_negative: bool) -> R<Exact> {
    let (p, q) = (a.den.unsigned_abs(), b.den.unsigned_abs());
    let g = gcd(p, q);
    let (x, y) = (Wide::product(a.num.unsigned_abs(), q / g), Wide::product(b.num.unsigned_abs(), p / g));
    let (negative, size) = match x.cmp(&y) {
        _ if (a.num < 0) == b_negative => (b_negative, x.plus(y)),
        Ordering::Less => (b_negative, y.minus(x)),
        _ => (a.num < 0, x.minus(y)),
    };
    // All that can still cancel is a divisor of `g`.
    let cut = gcd(size.over(g).1, g);
    let num = size.over(cut).0.narrow().ok_or_else(overflow)?;
    let den = (p / g).checked_mul(q / cut).ok_or_else(overflow)?;
    Ok(Exact { num: signed(negative, num)?, den: signed(false, den)? })
}

pub fn add(a: Exact, b: Exact) -> R<Exact> {
    sum_signed(a, b, b.num < 0)
}

pub fn sub(a: Exact, b: Exact) -> R<Exact> {
    sum_signed(a, b, b.num > 0)
}

/// `(a / p) * (b / q)`: what cancels does so first, so a product that does not fit is an answer that does not.
fn product(negative: bool, [a, b]: [u128; 2], [p, q]: [u128; 2]) -> R<Exact> {
    let (left, right) = (gcd(a, q), gcd(b, p));
    let num = (a / left).checked_mul(b / right).ok_or_else(overflow)?;
    let den = (p / right).checked_mul(q / left).ok_or_else(overflow)?;
    Ok(Exact { num: signed(negative, num)?, den: signed(false, den)? })
}

pub fn mul(a: Exact, b: Exact) -> R<Exact> {
    let nums = [a.num.unsigned_abs(), b.num.unsigned_abs()];
    product((a.num < 0) != (b.num < 0), nums, [a.den.unsigned_abs(), b.den.unsigned_abs()])
}

/// Divisor 0 fails `DivByZero`.
pub fn div(a: Exact, b: Exact) -> R<Exact> {
    if b.num == 0 {
        return Err(fail("DivByZero", Vec::new()));
    }
    let nums = [a.num.unsigned_abs(), b.den.unsigned_abs()];
    product((a.num < 0) != (b.num < 0), nums, [a.den.unsigned_abs(), b.num.unsigned_abs()])
}

pub fn neg(a: Exact) -> R<Exact> {
    sub(ZERO, a)
}

pub fn abs(a: Exact) -> R<Exact> {
    if a.num < 0 { neg(a) } else { Ok(a) }
}

/// A negative exponent stops `E-CLAIM`.
pub fn pow(a: Exact, n: Int) -> R<Exact> {
    if n < 0 {
        return Err(stop("E-CLAIM", "`^` with a negative exponent"));
    }
    let (mut left, mut square, mut power) = (n, a, ONE);
    while left > 0 {
        if left % 2 == 1 {
            power = mul(power, square)?;
        }
        left /= 2;
        if left > 0 {
            square = mul(square, square)?;
        }
    }
    Ok(power)
}

pub fn sum(xs: &[Exact]) -> R<Exact> {
    xs.iter().try_fold(ZERO, |all, x| add(all, *x))
}

/// `a * 10^scale`, rounded: a decimal of that scale.
pub fn round(a: Exact, scale: u32, mode: Rounding) -> R<Int> {
    let den = a.den.unsigned_abs();
    let (mut whole, mut rest) = (a.num.unsigned_abs() / den, a.num.unsigned_abs() % den);
    for _ in 0..scale {
        let (digit, left) = digit(rest, den);
        whole = whole.checked_mul(10).and_then(|w| w.checked_add(digit)).ok_or_else(overflow)?;
        rest = left;
    }
    mode.finish(a.num < 0, whole, rest, den)
}

/// The next digit after the point of `rest / den`, which is below 1, and what is left after it.
fn digit(rest: u128, den: u128) -> (u128, u128) {
    let (digit, left) = Wide::product(rest, 10).over(den);
    (digit.narrow().unwrap_or_default(), left)
}

/// Whether the decimal of `a` has an end: no prime but 2 and 5 is left below.
fn ends(a: Exact) -> bool {
    let mut den = a.den.unsigned_abs();
    den >>= den.trailing_zeros();
    while den.is_multiple_of(5) {
        den /= 5;
    }
    den == 1
}

/// With its currency: `1.075USD`, and `1/3[USD]`.
pub fn in_currency(a: Exact, code: &str) -> String {
    if ends(a) { format!("{}{code}", a.show()) } else { format!("{}[{code}]", a.show()) }
}

/// `1.075` where the decimal has an end, else `1/3`.
impl Show for Exact {
    fn show(&self) -> String {
        if !ends(*self) {
            return format!("{}/{}", self.num, self.den);
        }
        let (size, den) = (self.num.unsigned_abs(), self.den.unsigned_abs());
        let mut text = format!("{}{}", if self.num < 0 { "-" } else { "" }, size / den);
        let mut rest = size % den;
        if rest > 0 {
            text.push('.');
        }
        while rest > 0 {
            let (next, left) = digit(rest, den);
            text.push_str(&next.to_string());
            rest = left;
        }
        text
    }
}

impl PartialOrd for Exact {
    fn partial_cmp(&self, other: &Exact) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Exact {
    fn cmp(&self, other: &Exact) -> Ordering {
        let size = |a: &Exact, b: &Exact| Wide::product(a.num.unsigned_abs(), b.den.unsigned_abs());
        match (self.num < 0, other.num < 0) {
            (false, false) => size(self, other).cmp(&size(other, self)),
            (true, true) => size(other, self).cmp(&size(self, other)),
            (negative, _) => {
                if negative {
                    Ordering::Less
                } else {
                    Ordering::Greater
                }
            }
        }
    }
}
