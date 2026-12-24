//! Whole numbers of 256 bits: what stands between two numbers of 128 bits and an exact answer that fits again.

/// `high * 2^128 + low`; ordered by value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Wide {
    high: u128,
    low: u128,
}

const HALF: u128 = u64::MAX as u128;

impl Wide {
    pub fn product(a: u128, b: u128) -> Wide {
        let (a1, a0, b1, b0) = (a >> 64, a & HALF, b >> 64, b & HALF);
        let (low, left, right) = (a0 * b0, a1 * b0, a0 * b1);
        let middle = (low >> 64) + (left & HALF) + (right & HALF);
        Wide { high: a1 * b1 + (left >> 64) + (right >> 64) + (middle >> 64), low: (middle << 64) | (low & HALF) }
    }

    /// The sum of two products of numbers below `2^127`, which has room.
    pub fn plus(self, other: Wide) -> Wide {
        let (low, carry) = self.low.overflowing_add(other.low);
        Wide { high: self.high + other.high + u128::from(carry), low }
    }

    /// `self - other`, which is not above `self`.
    pub fn minus(self, other: Wide) -> Wide {
        let (low, borrow) = self.low.overflowing_sub(other.low);
        Wide { high: self.high - other.high - u128::from(borrow), low }
    }

    /// The quotient by `d` and what is left.
    pub fn over(self, d: u128) -> (Wide, u128) {
        if self.high == 0 {
            return (Wide { high: 0, low: self.low / d }, self.low % d);
        }
        let (mut quotient, mut left, mut low) = (0, self.high % d, self.low);
        for _ in 0..u128::BITS {
            let carry = left >> 127 == 1;
            left = (left << 1) | (low >> 127);
            low <<= 1;
            quotient <<= 1;
            if carry || left >= d {
                left = left.wrapping_sub(d);
                quotient |= 1;
            }
        }
        (Wide { high: self.high / d, low: quotient }, left)
    }

    /// The number, when 128 bits hold it.
    pub fn narrow(self) -> Option<u128> {
        (self.high == 0).then_some(self.low)
    }
}
