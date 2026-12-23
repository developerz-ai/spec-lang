//! Fractions of 128 bits. `None` where a part does not fit: whoever asked gives up.

use crate::term::gcd;
use std::cmp::Ordering;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ratio {
    pub num: i128,
    /// Above 0, and without a common divisor with `num`.
    pub den: i128,
}

impl Ratio {
    pub const ZERO: Ratio = Ratio { num: 0, den: 1 };
    pub const ONE: Ratio = Ratio { num: 1, den: 1 };

    pub fn int(num: i128) -> Ratio {
        Ratio { num, den: 1 }
    }

    fn new(num: i128, den: i128) -> Option<Ratio> {
        if den == 1 {
            return Some(Ratio { num, den });
        }
        let g = gcd(num, den).max(1);
        let (num, den) = (num / g, den / g);
        if den < 0 {
            Some(Ratio { num: num.checked_neg()?, den: den.checked_neg()? })
        } else {
            Some(Ratio { num, den })
        }
    }

    pub fn add(self, b: Ratio) -> Option<Ratio> {
        if self.den == 1 && b.den == 1 {
            return Some(Ratio::int(self.num.checked_add(b.num)?));
        }
        let num = self.num.checked_mul(b.den)?.checked_add(b.num.checked_mul(self.den)?)?;
        Ratio::new(num, self.den.checked_mul(b.den)?)
    }

    pub fn mul(self, b: Ratio) -> Option<Ratio> {
        // Across first, so that the products stay small.
        let (g, h) = (gcd(self.num, b.den).max(1), gcd(b.num, self.den).max(1));
        Ratio::new((self.num / g).checked_mul(b.num / h)?, (self.den / h).checked_mul(b.den / g)?)
    }

    pub fn neg(self) -> Option<Ratio> {
        Some(Ratio { num: self.num.checked_neg()?, den: self.den })
    }

    /// Of a number that is not 0.
    pub fn inverse(self) -> Option<Ratio> {
        if self.num == 0 { None } else { Ratio::new(self.den, self.num) }
    }

    pub fn cmp(self, b: Ratio) -> Option<Ordering> {
        if self.den == b.den {
            return Some(self.num.cmp(&b.num));
        }
        Some(self.num.checked_mul(b.den)?.cmp(&b.num.checked_mul(self.den)?))
    }

    pub fn floor(self) -> i128 {
        self.num.div_euclid(self.den)
    }
}
