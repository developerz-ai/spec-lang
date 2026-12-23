//! An `Int` and a `Text`: the two draws that lean on tables.

use crate::rng::Rng;

/// Where a machine word or a double breaks.
const EDGES: &[i128] = &[
    0,
    1,
    -1,
    2_147_483_647,
    2_147_483_648,
    9_007_199_254_740_992,
    9_007_199_254_740_993,
    9_223_372_036_854_775_807,
    9_223_372_036_854_775_808,
    -9_223_372_036_854_775_808,
    18_446_744_073_709_551_616,
];

/// Small numbers most of the time, then [`EDGES`], then large ones.
pub fn int(rng: &mut Rng) -> i128 {
    match rng.below(100) {
        0..35 => rng.between(0, 10),
        35..55 => rng.between(11, 100),
        55..70 => rng.between(-10, -1),
        70..80 => rng.pick(EDGES).copied().unwrap_or(0),
        80..90 => rng.between(101, 1 << 62),
        _ => -rng.between(11, 1 << 62),
    }
}

const WORD: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789-";

/// Unicode space, controls, astral characters, and what a shell or a string literal reads as its own.
const MIX: &[char] = &[
    'a', 'Z', ' ', '\t', '\n', 'é', 'ß', '中', '😀', '\u{3000}', '\u{85}', '\u{A0}', '\u{200B}', '\u{FEFF}', '\u{7F}',
    '\u{1}', '"', '\\', '{', '}', '#', '-',
];

/// Text from one of four alphabets: shell-safe words, printable ASCII, [`MIX`], or empty.
pub fn text(rng: &mut Rng) -> String {
    fn chars(rng: &mut Rng, n: u64, one: impl Fn(&mut Rng) -> char) -> String {
        (0..n).map(|_| one(rng)).collect()
    }
    match rng.below(4) {
        0 => {
            let n = 1 + rng.below(8);
            chars(rng, n, |r| char::from(*r.pick(WORD).unwrap_or(&b'a')))
        }
        1 => {
            let n = rng.below(13);
            chars(rng, n, |r| char::from(u8::try_from(32 + r.below(95)).unwrap_or(b'a')))
        }
        2 => {
            let n = rng.below(9);
            chars(rng, n, |r| *r.pick(MIX).unwrap_or(&'a'))
        }
        _ => String::new(),
    }
}
