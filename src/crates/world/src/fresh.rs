//! Identities a program makes: each a function of the seed and of how many came before.

/// The `n`-th identity under `seed`: `2^32 + (((n xor (seed mod 2^32)) * 0x9E3779B1) mod 2^32)`. An odd factor maps the
/// words one to one, so the first `2^32` differ from each other, in an order that hangs on the seed. None is below
/// `2^32`, where the ones that a test writes by hand are.
pub fn id(seed: u64, n: u64) -> i128 {
    let word = (n ^ (seed & 0xFFFF_FFFF)).wrapping_mul(0x9E37_79B1) & 0xFFFF_FFFF;
    i128::from(word) + (1 << 32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// Worked out with whole numbers of any size, outside this file.
    #[test]
    fn the_formula_gives_these() {
        assert_eq!(id(0, 0), 4_294_967_296);
        assert_eq!(id(0, 1), 6_949_403_057);
        assert_eq!(id(7, 0), 5_696_148_439);
        assert_eq!(id(u64::MAX, 3), 6_562_126_140);
    }

    #[test]
    fn none_comes_twice_and_none_is_one_a_test_writes() {
        for seed in [0, 1, u64::MAX] {
            let ids: BTreeSet<i128> = (0..10_000).map(|n| id(seed, n)).collect();
            assert_eq!(ids.len(), 10_000);
            assert!(ids.iter().all(|i| *i >= 1 << 32));
        }
        assert_ne!((0..9).map(|n| id(1, n)).collect::<Vec<_>>(), (0..9).map(|n| id(2, n)).collect::<Vec<_>>());
    }
}
