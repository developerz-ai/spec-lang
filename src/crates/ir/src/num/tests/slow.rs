//! Whole numbers of any size, and rounding by its definition. Slow and plain on purpose, and nothing of the code
//! under test: digits in base 2^16, multiplied as on paper, divided one bit at a time.

use super::Rounding;
use std::cmp::Ordering;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Int {
    negative: bool,
    /// Lowest first, no zeros at the top.
    digits: Vec<u32>,
}

const BASE: u32 = 1 << 16;

impl Int {
    fn of(negative: bool, mut digits: Vec<u32>) -> Int {
        while digits.last() == Some(&0) {
            digits.pop();
        }
        Int { negative: negative && !digits.is_empty(), digits }
    }

    pub fn new(n: i128) -> Int {
        Int::of(n < 0, Int::size(n.unsigned_abs()).digits)
    }

    pub fn size(n: u128) -> Int {
        Int::of(false, (0..8).map(|i| (n >> (16 * i)) as u32 % BASE).collect())
    }

    /// `base ^ n`.
    pub fn pow(base: i128, n: u32) -> Int {
        (0..n).fold(Int::new(1), |all, _| all.mul(&Int::new(base)))
    }

    pub fn is_zero(&self) -> bool {
        self.digits.is_empty()
    }

    pub fn neg(&self) -> Int {
        Int::of(!self.negative, self.digits.clone())
    }

    pub fn abs(&self) -> Int {
        Int::of(false, self.digits.clone())
    }

    pub fn add(&self, other: &Int) -> Int {
        let digit = |x: &Int, i: usize| x.digits.get(i).copied().unwrap_or(0);
        let (big, small) = if self.abs().cmp(&other.abs()).is_lt() { (other, self) } else { (self, other) };
        let mut carry = 0;
        let mut out = Vec::new();
        for i in 0..=big.digits.len() {
            let (a, b) = (digit(big, i), digit(small, i));
            let sum = if big.negative == small.negative { a + b + carry } else { BASE + a - b - carry };
            carry = if big.negative == small.negative { sum / BASE } else { u32::from(sum < BASE) };
            out.push(sum % BASE);
        }
        Int::of(big.negative, out)
    }

    pub fn sub(&self, other: &Int) -> Int {
        self.add(&other.neg())
    }

    pub fn mul(&self, other: &Int) -> Int {
        let mut out = vec![0u64; self.digits.len() + other.digits.len() + 1];
        for (i, a) in self.digits.iter().enumerate() {
            for (j, b) in other.digits.iter().enumerate() {
                out[i + j] += u64::from(a * b);
            }
        }
        for i in 1..out.len() {
            out[i] += out[i - 1] / u64::from(BASE);
            out[i - 1] %= u64::from(BASE);
        }
        Int::of(self.negative != other.negative, out.into_iter().map(|d| d as u32).collect())
    }

    /// Down to minus infinity, for a divisor above 0: `self = quotient * d + rest`, `0 <= rest < d`.
    pub fn div_floor(&self, d: &Int) -> (Int, Int) {
        // One digit less than the divisor has is less than the divisor.
        let left = self.digits.len().saturating_sub(d.digits.len() - 1);
        let (mut quotient, mut rest) = (Int::new(0), Int::of(false, self.digits[left..].to_vec()));
        for bit in (0..left * 16).rev() {
            let one = i128::from(self.digits[bit / 16] >> (bit % 16) & 1);
            rest = rest.add(&rest).add(&Int::new(one));
            quotient = quotient.add(&quotient);
            if rest.cmp(d).is_ge() {
                rest = rest.sub(d);
                quotient = quotient.add(&Int::new(1));
            }
        }
        match (self.negative, rest.is_zero()) {
            (false, _) => (quotient, rest),
            (true, true) => (quotient.neg(), rest),
            (true, false) => (quotient.neg().sub(&Int::new(1)), d.sub(&rest)),
        }
    }

    fn half(&self) -> Int {
        let above = |i: usize| self.digits.get(i + 1).map_or(0, |d| d % 2 * (BASE / 2));
        Int::of(self.negative, self.digits.iter().enumerate().map(|(i, d)| d / 2 + above(i)).collect())
    }

    pub fn narrow(&self) -> Option<i128> {
        if self.digits.len() > 8 {
            return None;
        }
        let size = self.digits.iter().rev().fold(0u128, |all, d| all << 16 | u128::from(*d));
        if self.negative { 0i128.checked_sub_unsigned(size) } else { i128::try_from(size).ok() }
    }

    pub fn cmp(&self, other: &Int) -> Ordering {
        let size = self.digits.len().cmp(&other.digits.len());
        let size = size.then_with(|| self.digits.iter().rev().cmp(other.digits.iter().rev()));
        match (self.negative, other.negative) {
            (false, false) => size,
            (true, true) => size.reverse(),
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
        }
    }
}

/// The greatest common divisor by halving and subtracting. `a` and `b` are not 0.
fn gcd(a: &Int, b: &Int) -> Int {
    let even = |x: &Int| x.digits[0].is_multiple_of(2);
    let (mut a, mut b, mut twos) = (a.abs(), b.abs(), 0);
    while even(&a) && even(&b) {
        (a, b, twos) = (a.half(), b.half(), twos + 1);
    }
    while a != b {
        if even(&a) {
            a = a.half();
        } else if even(&b) {
            b = b.half();
        } else if a.cmp(&b).is_gt() {
            a = a.sub(&b);
        } else {
            b = b.sub(&a);
        }
    }
    a.mul(&Int::pow(2, twos))
}

/// The fraction `a / b` with nothing left to cancel and a denominator above 0.
pub fn reduced(a: &Int, b: &Int) -> (Int, Int) {
    let common = if a.is_zero() { b.abs() } else { gcd(a, b) };
    let a = if b.negative { a.neg() } else { a.clone() };
    (a.div_floor(&common).0, b.abs().div_floor(&common).0)
}

/// `a / b` rounded, `b` above 0: of the two whole numbers around it, the one the definition of the mode names.
pub fn round(a: &Int, b: &Int, mode: Rounding) -> Int {
    let (below, rest) = a.div_floor(b);
    if rest.is_zero() {
        return below;
    }
    let above = below.add(&Int::new(1));
    let (to_zero, from_zero) = if a.negative { (&above, &below) } else { (&below, &above) };
    let nearest = |half: &Int| match rest.cmp(&b.sub(&rest)) {
        Ordering::Less => below.clone(),
        Ordering::Greater => above.clone(),
        Ordering::Equal => half.clone(),
    };
    let even = if below.digits.first().copied().unwrap_or(0) % 2 == 0 { &below } else { &above };
    match mode {
        Rounding::Floor => below,
        Rounding::Ceil => above,
        Rounding::Trunc => to_zero.clone(),
        Rounding::Away => from_zero.clone(),
        Rounding::HalfEven => nearest(even),
        Rounding::HalfAway => nearest(from_zero),
    }
}
