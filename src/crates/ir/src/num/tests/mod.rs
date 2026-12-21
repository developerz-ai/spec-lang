//! Every operation against [`slow`], which computes the same by definition on whole numbers of any size.

mod arith;
mod float;
mod literal;
pub mod slow;

use super::*;
use slow::Int;

/// SplitMix64: numbers that are the same on every host.
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    /// Any size is as likely as any other, so are the two signs, and the edges come often.
    fn int(&mut self) -> i128 {
        const EDGES: [i128; 9] =
            [0, 1, -1, i128::MIN, i128::MIN + 1, i128::MAX, 10i128.pow(38), 1 << 64, -(1 << 53) - 1];
        if self.below(8) == 0 {
            return EDGES[self.below(9) as usize];
        }
        let n = (u128::from(self.next()) << 64 | u128::from(self.next())) >> self.below(128);
        n as i128
    }

    fn ratio(&mut self) -> Ratio {
        loop {
            if let Ok(x) = Ratio::new(self.int(), self.int()) {
                return x;
            }
        }
    }

    fn mode(&mut self) -> Rounding {
        Rounding::ALL[self.below(6) as usize]
    }
}

/// `a / b` as [`slow`] has it: reduced, and refused where a part is past 128 bits.
fn slow_ratio(a: &Int, b: &Int) -> Result<(i128, i128), ArithError> {
    let (num, den) = slow::reduced(a, b);
    num.narrow().zip(den.narrow()).ok_or(ArithError::TooLarge)
}

fn parts(x: Result<Ratio, ArithError>) -> Result<(i128, i128), ArithError> {
    x.map(|x| (x.num(), x.den()))
}
