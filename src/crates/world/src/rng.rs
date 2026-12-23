//! A small seeded generator (SplitMix64), so results never depend on a
//! library's version or on the host. Every printer's test runtime implements
//! the same one (`crates/lir/README.md`, Seeds).

/// SplitMix64.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed)
    }

    /// What [`Self::new`] takes to go on from here.
    pub fn state(&self) -> u64 {
        self.0
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// In `0..n` (`0` when `n == 0`): `next_u64() % n`.
    pub fn below(&mut self, n: u64) -> u64 {
        if n == 0 { 0 } else { self.next_u64() % n }
    }

    /// In `lo..=hi`: two draws make a 128-bit number, high first, modulo the span.
    pub fn between(&mut self, lo: i128, hi: i128) -> i128 {
        if hi <= lo {
            return lo;
        }
        let r = u128::from(self.next_u64()) << 64 | u128::from(self.next_u64());
        // The span of the whole of `i128` is one more than a `u128` holds.
        match hi.abs_diff(lo).checked_add(1) {
            Some(span) => lo.wrapping_add_unsigned(r % span),
            None => lo.wrapping_add_unsigned(r),
        }
    }

    /// True with probability `num / den`: `below(den) < num`.
    pub fn chance(&mut self, num: u64, den: u64) -> bool {
        self.below(den) < num
    }

    /// `xs[below(len)]`.
    pub fn pick<'a, T>(&mut self, xs: &'a [T]) -> Option<&'a T> {
        xs.get(usize::try_from(self.below(xs.len() as u64)).unwrap_or(0))
    }
}

/// The seed of run `index` of the check `name`: FNV-1a of the name, mixed
/// with the base seed, then one SplitMix64 step. Adding a check never changes
/// another's inputs.
pub fn seed_for(base: u64, name: &str, index: u64) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in name.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    Rng::new(h ^ base.rotate_left(17) ^ index.wrapping_mul(0x9E37_79B9_7F4A_7C15)).next_u64()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_numbers() {
        let mut r = Rng::new(0);
        assert_eq!([r.next_u64(), r.next_u64()], [0xE220_A839_7B1D_CDAF, 0x6E78_9E6A_A1B9_65F4]);
        assert_ne!(seed_for(0, "a", 0), seed_for(0, "b", 0));
        assert_ne!(seed_for(0, "a", 0), seed_for(0, "a", 1));
    }

    #[test]
    fn between_stays_between() {
        let mut r = Rng::new(1);
        assert!((0..1000).all(|_| (-3..=3).contains(&r.between(-3, 3))));
        for (lo, hi) in [(i128::MIN, i128::MAX), (i128::MIN, 0), (-1, i128::MAX), (i128::MAX, i128::MAX)] {
            assert!((0..100).all(|_| (lo..=hi).contains(&r.between(lo, hi))));
        }
    }
}
