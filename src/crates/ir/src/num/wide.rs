//! Unsigned steps of 256 bits: the exact product of two 128-bit numbers, before it is divided or rounded.

/// `hi * 2^128 + lo`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Wide {
    hi: u128,
    lo: u128,
}

impl Wide {
    pub fn product(a: u128, b: u128) -> Wide {
        const LOW: u128 = u64::MAX as u128;
        let (a1, a0, b1, b0) = (a >> 64, a & LOW, b >> 64, b & LOW);
        let (middle, over) = (a1 * b0).overflowing_add(a0 * b1);
        let (lo, carry) = (a0 * b0).overflowing_add(middle << 64);
        Wide { hi: a1 * b1 + (middle >> 64) + (u128::from(over) << 64) + u128::from(carry), lo }
    }

    pub fn times(self, b: u128) -> Option<Wide> {
        let (low, high) = (Wide::product(self.lo, b), Wide::product(self.hi, b));
        let hi = high.narrow()?.checked_add(low.hi)?;
        Some(Wide { hi, lo: low.lo })
    }

    pub fn plus(self, other: Wide) -> Option<Wide> {
        let (lo, carry) = self.lo.overflowing_add(other.lo);
        let hi = self.hi.checked_add(other.hi)?.checked_add(u128::from(carry))?;
        Some(Wide { hi, lo })
    }

    pub fn abs_diff(self, other: Wide) -> Wide {
        let (a, b) = if self >= other { (self, other) } else { (other, self) };
        let (lo, borrow) = a.lo.overflowing_sub(b.lo);
        Wide { hi: a.hi - b.hi - u128::from(borrow), lo }
    }

    /// Quotient and remainder. `d` is not 0.
    pub fn div_rem(self, d: u128) -> (Wide, u128) {
        let (hi, mut rem) = (self.hi / d, self.hi % d);
        if rem == 0 {
            return (Wide { hi, lo: self.lo / d }, self.lo % d);
        }
        let mut lo = 0;
        for bit in (0..128).rev() {
            let over = rem >> 127 == 1;
            rem = rem << 1 | (self.lo >> bit & 1);
            if over || rem >= d {
                rem = rem.wrapping_sub(d);
                lo |= 1 << bit;
            }
        }
        (Wide { hi, lo }, rem)
    }

    /// The number, where it fits in 128 bits.
    pub fn narrow(self) -> Option<u128> {
        (self.hi == 0).then_some(self.lo)
    }
}

/// The greatest common divisor; of `0` and `b`, `b`.
pub(super) fn gcd(mut a: u128, mut b: u128) -> u128 {
    while a != 0 {
        (a, b) = (b % a, a);
    }
    b
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Rng, slow::Int};
    use super::*;

    fn int(x: Wide) -> Int {
        Int::size(x.hi).mul(&Int::pow(2, 128)).add(&Int::size(x.lo))
    }

    /// Every size up to the full 128 bits, and the ends.
    fn any(rng: &mut Rng) -> u128 {
        match rng.below(8) {
            0 => u128::MAX,
            1 => 1 << rng.below(128),
            _ => (u128::from(rng.next()) << 64 | u128::from(rng.next())) >> rng.below(128),
        }
    }

    #[test]
    fn steps_of_256_bits_are_those_on_paper() {
        let mut rng = Rng(30);
        let most = int(Wide { hi: u128::MAX, lo: u128::MAX });
        let fits = |x: Int| x.cmp(&most).is_le().then_some(x);
        for _ in 0..500 {
            let (a, b, d) = (any(&mut rng), any(&mut rng), any(&mut rng));
            assert_eq!(int(Wide::product(a, b)), Int::size(a).mul(&Int::size(b)));
            let (x, y) = (Wide { hi: a, lo: b }, Wide { hi: any(&mut rng), lo: any(&mut rng) });
            assert_eq!(x.times(d).map(int), fits(int(x).mul(&Int::size(d))));
            assert_eq!(x.plus(y).map(int), fits(int(x).add(&int(y))));
            assert_eq!(int(x.abs_diff(y)), int(x).sub(&int(y)).abs());
            if d != 0 {
                let (quotient, rem) = x.div_rem(d);
                assert_eq!((int(quotient), Int::size(rem)), int(x).div_floor(&Int::size(d)));
            }
        }
    }
}
