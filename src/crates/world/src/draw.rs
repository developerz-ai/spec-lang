//! The draws that lean on tables: a whole number, a size, a text.

use crate::rng::Rng;

/// How many sets of a law's other parameters one trace is judged with.
pub const SETS: usize = 8;

/// Where a machine word or a double breaks.
const EDGES: &[i128] = &[
    0x80,
    0x100,
    0x8000,
    0x1_0000,
    0x8000_0000,
    0x1_0000_0000,
    0x20_0000_0000_0000,
    0x8000_0000_0000_0000,
    0x1_0000_0000_0000_0000,
];

/// What a draw gave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Drawn<T> {
    Value(T),
    /// Something near what the program mentions or holds: whoever knows the program draws that.
    Near,
}

/// A whole number with no bounds: a small one, one of any magnitude, one where a machine word breaks.
pub fn int(rng: &mut Rng) -> Drawn<i128> {
    Drawn::Value(match rng.below(16) {
        0..5 => rng.between(0, 10),
        5..7 => rng.between(-10, -1),
        7 => rng.between(11, 100),
        8..10 => magnitude(rng),
        10 => {
            let edge = rng.pick(EDGES).copied().unwrap_or(0) + rng.between(-1, 1);
            if rng.chance(1, 3) { -edge } else { edge }
        }
        _ => return Drawn::Near,
    })
}

/// Nanoseconds in the units a length of time is written with, ascending.
pub const UNITS: [i128; 7] =
    [1, 1_000, 1_000_000, 1_000_000_000, 60_000_000_000, 3_600_000_000_000, 86_400_000_000_000];

/// A length of time in nanoseconds: none, a few of one of the units, before the beginning, or of any magnitude.
pub fn time(rng: &mut Rng) -> Drawn<i128> {
    Drawn::Value(match rng.below(16) {
        0..2 => 0,
        2..9 => return Drawn::Near,
        9..14 => few(rng),
        14 => -few(rng),
        _ => magnitude(rng),
    })
}

/// One to sixty of one unit of time.
pub fn few(rng: &mut Rng) -> i128 {
    let unit = rng.pick(&UNITS).copied().unwrap_or(1);
    unit * rng.between(1, 60)
}

/// Of a length in bits drawn first: as likely between 256 and 511 as between 2^40 and 2^41 - 1. One in four is
/// negative.
pub fn magnitude(rng: &mut Rng) -> i128 {
    let n = of_bits(rng, 63);
    if rng.chance(1, 4) { -n } else { n }
}

/// A number above zero of at most `most` bits, each length as likely.
fn of_bits(rng: &mut Rng, most: u64) -> i128 {
    let top = 1 << rng.below(most);
    rng.between(top, 2 * top - 1)
}

/// A number that may be of `lo..=hi`; outside it says nothing, and any number of the range is drawn. An end, one beside
/// an end, one of any distance from the end closest to zero, or any.
pub fn range(rng: &mut Rng, lo: i128, hi: i128) -> Drawn<i128> {
    Drawn::Value(match rng.below(16) {
        0..3 => rng.pick(&[lo, hi, lo.saturating_add(1), hi.saturating_sub(1)]).copied().unwrap_or(lo),
        3..7 => return Drawn::Near,
        7..10 => {
            let bits = u64::from(128 - hi.abs_diff(lo).leading_zeros()).clamp(1, 126);
            let away = of_bits(rng, bits);
            if hi <= 0 { hi.saturating_sub(away) } else { lo.max(0).saturating_add(away) }
        }
        _ => rng.between(lo, hi),
    })
}

/// The most items a collection has, by how deep it is; deeper it is as the last.
const MOST: [u64; 4] = [40, 8, 3, 2];

/// How many items a collection has that is inside `deep` others and values of recursive types.
pub fn size(rng: &mut Rng, mentioned: &[i128], deep: usize) -> u64 {
    count(rng, mentioned, MOST.get(deep).or(MOST.last()).copied().unwrap_or(0))
}

/// Few most of the time, sometimes near a number the program mentions; at most `most`.
fn count(rng: &mut Rng, mentioned: &[i128], most: u64) -> u64 {
    let n = match rng.below(16) {
        0..2 => 0,
        2..5 => 1,
        5..8 => 2,
        8..10 => 3,
        10..13 => 4 + rng.below(5),
        13 => 9 + rng.below(32),
        _ => {
            let sizes: Vec<u64> =
                mentioned.iter().filter_map(|n| u64::try_from(*n).ok()).filter(|n| (2..=most).contains(n)).collect();
            match rng.pick(&sizes) {
                Some(n) => n + rng.below(3) - 1,
                None => 4 + rng.below(5),
            }
        }
    };
    n.min(most)
}

const WORD: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789-ABZ";

/// Unicode space, controls, astral characters, letters that change size or shape in another case, marks that join the
/// letter before them, and what a shell or a string literal reads as its own.
const MIX: &[char] = &[
    'a', 'Z', ' ', '\t', '\n', '\r', '\0', 'é', 'e', '\u{301}', 'ß', 'İ', 'Σ', 'ς', 'ǅ', '中', '😀', '👩', '\u{200D}',
    '\u{3000}', '\u{85}', '\u{A0}', '\u{200B}', '\u{2028}', '\u{FEFF}', '\u{7F}', '\u{1}', '"', '\'', '\\', '{', '}',
    '#', '-', '/', '%', '٣',
];

const SEPARATORS: &[&str] = &[" ", ",", "\n", "-", ".", "/", ":", ", "];

/// The most characters of a text drawn for its length.
const LONGEST: u64 = 1000;

/// A text: a word, printable ASCII, [`MIX`], nothing, one of a length the program mentions, one it mentions, alone or
/// between words, or one near one.
pub fn text(rng: &mut Rng, ints: &[i128], texts: &[String]) -> Drawn<String> {
    Drawn::Value(match rng.below(16) {
        0..3 => word(rng),
        3..5 => (0..rng.below(13)).map(|_| char::from(u8::try_from(32 + rng.below(95)).unwrap_or(b' '))).collect(),
        5..8 => (0..rng.below(9)).map(|_| *rng.pick(MIX).unwrap_or(&' ')).collect(),
        8 => String::new(),
        9..11 => {
            let n = usize::try_from(count(rng, ints, LONGEST)).unwrap_or(0);
            word(rng).chars().cycle().take(n).collect()
        }
        11..14 => {
            let between = if rng.chance(1, 4) { None } else { rng.pick(texts).map(String::as_str) };
            let between = between.or_else(|| rng.pick(SEPARATORS).copied()).unwrap_or(" ");
            let words: Vec<String> =
                (0..1 + rng.below(4)).map(|_| if rng.chance(1, 3) { String::new() } else { word(rng) }).collect();
            if words.len() == 1 { between.to_string() } else { words.join(between) }
        }
        _ => return Drawn::Near,
    })
}

pub fn word(rng: &mut Rng) -> String {
    (0..1 + rng.below(8)).map(|_| char::from(*rng.pick(WORD).unwrap_or(&b'a'))).collect()
}

/// `t` with every ASCII letter in the other case, with one character more, or with one less.
pub fn like(rng: &mut Rng, t: &str) -> String {
    match rng.below(4) {
        0..2 => t
            .chars()
            .map(|c| if c.is_ascii_lowercase() { c.to_ascii_uppercase() } else { c.to_ascii_lowercase() })
            .collect(),
        2 => format!("{t}{}", rng.pick(&[' ', 'a', '0']).unwrap_or(&' ')),
        _ => {
            let mut shorter = t.to_string();
            shorter.pop();
            shorter
        }
    }
}
