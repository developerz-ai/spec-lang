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

/// A day of the calendar, in days from 1970-01-01: one of these years, one where February, a year or a month ends, or
/// any there is.
pub fn date(rng: &mut Rng) -> Drawn<i128> {
    Drawn::Value(match rng.below(16) {
        0..7 => return Drawn::Near,
        7..11 => day(rng),
        11..13 => first_of(rng.between(1890, 2110), 3) - i128::from(rng.below(3)),
        13 => first_of(rng.between(1890, 2110), 1) - i128::from(rng.below(2)),
        14 => {
            let year = rng.between(2020, 2031);
            first_of(year, rng.between(1, 12)) - i128::from(rng.below(2))
        }
        _ => rng.between(FIRST_DAY, LAST_DAY),
    })
}

/// 0001-01-01 and 9999-12-31, in days from 1970-01-01.
const FIRST_DAY: i128 = -719_162;
const LAST_DAY: i128 = 2_932_896;

/// A day of these years: 2020-01-01 to 2031-12-31.
pub fn day(rng: &mut Rng) -> i128 {
    rng.between(18_262, 22_644)
}

/// The first of a month, in days from 1970-01-01.
fn first_of(year: i128, month: i128) -> i128 {
    // Years that begin in March end with the day that not every year has.
    let (year, month) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) };
    365 * year + year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400) + (153 * month + 2) / 5 - 719_468
}

/// An address in its normal form: one that the check mentions, or one made of parts that are easily taken for others.
pub fn url(rng: &mut Rng, mentioned: &[String]) -> String {
    if rng.below(16) < 5
        && let Some(url) = rng.pick(mentioned)
    {
        return url.clone();
    }
    URL_PARTS
        .iter()
        .filter_map(|(odds, some)| if *odds == 1 || rng.chance(1, *odds) { rng.pick(some) } else { None })
        .copied()
        .collect()
}

/// Scheme, user, host, port, path, query and fragment: how rarely each is there, and what it is one of.
const URL_PARTS: &[(u64, &[&str])] = &[
    (1, &["https://", "https://", "https://", "http://", "wss://", "postgres://"]),
    (8, &["ada@", "ada:pw@"]),
    (1, &["a.example", "b.example", "www.a.example", "localhost", "127.0.0.1", "10.0.0.1", "[::1]", "[2001:db8::1]"]),
    (4, &[":1", ":8080", ":8443", ":65535"]),
    (1, &["/", "/", "/a", "/a/b", "/a/", "/a%20b", "//a", "/a@b:1"]),
    (4, &["?a=1", "?a=1&b=%26", "?", "?a=/?@:"]),
    (8, &["#a", "#", "#a?b/c", "#a#b"]),
];

/// A decimal with `digits` after the point, in units of the last one.
pub fn units(rng: &mut Rng, digits: u32) -> Drawn<i128> {
    Drawn::Value(match rng.below(16) {
        0..2 => 0,
        2..9 => return Drawn::Near,
        9..13 => few_units(rng, digits),
        13 => -few_units(rng, digits),
        _ => magnitude(rng),
    })
}

/// One to a hundred of the last digit, or of a whole.
pub fn few_units(rng: &mut Rng, digits: u32) -> i128 {
    let n = rng.between(1, 100);
    if rng.chance(1, 2) { n * 10i128.pow(digits.min(30)) } else { n }
}

/// A decimal nobody has rounded: a numerator, and a denominator above zero.
pub fn fraction(rng: &mut Rng) -> Drawn<(i128, i128)> {
    Drawn::Value(match rng.below(16) {
        0..2 => (0, 1),
        2..9 => return Drawn::Near,
        9..12 => few_parts(rng),
        12 => {
            let (n, of) = few_parts(rng);
            (-n, of)
        }
        13..15 => (rng.between(-20, 20), rng.between(1, 12)),
        _ => (magnitude(rng), tens(rng)),
    })
}

/// One to a hundred, with up to three digits after the point.
pub fn few_parts(rng: &mut Rng) -> (i128, i128) {
    (rng.between(1, 100), tens(rng))
}

/// 1, 10, 100 or 1000.
fn tens(rng: &mut Rng) -> i128 {
    [1, 10, 100, 1000][usize::try_from(rng.below(4)).unwrap_or(0)]
}

/// What has rules of its own among floats, and the first whole number whose neighbour is none.
const ODD: [f64; 6] = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 5e-324, f64::MAX, 9_007_199_254_740_992.0];

/// A float: whole, with a few digits, halved a few times, of any magnitude, or [`ODD`].
pub fn float(rng: &mut Rng) -> Drawn<f64> {
    Drawn::Value(match rng.below(16) {
        0 => 0.0,
        1 => rng.pick(&ODD).copied().unwrap_or(0.0),
        2..4 => rng.between(-10, 10) as f64,
        4..9 => return Drawn::Near,
        9..13 => part(rng),
        13 => {
            let n = rng.between(-1000, 1000) as f64;
            n / (1u64 << rng.below(11)) as f64
        }
        _ => {
            let digits = rng.between(1 << 52, (1 << 53) - 1) as f64;
            let size = digits * 2f64.powi(i32::try_from(rng.between(-80, 20)).unwrap_or(0));
            if rng.chance(1, 2) { -size } else { size }
        }
    })
}

/// A float with up to three digits after the point.
pub fn part(rng: &mut Rng) -> f64 {
    let n = rng.between(-1000, 1000) as f64;
    n / tens(rng) as f64
}

/// A float that may be from `lo` to `hi`; outside it says nothing, and one [`inside`] is drawn.
pub fn float_range(rng: &mut Rng, lo: f64, hi: f64) -> Drawn<f64> {
    Drawn::Value(match rng.below(16) {
        0..3 => rng.pick(&[lo, hi, lo.next_up(), hi.next_down()]).copied().unwrap_or(lo),
        3..7 => return Drawn::Near,
        _ => inside(rng, lo, hi),
    })
}

/// One of 1001 floats from `lo` to `hi`.
pub fn inside(rng: &mut Rng, lo: f64, hi: f64) -> f64 {
    let share = rng.between(0, 1000) as f64 / 1000.0;
    (lo + (hi - lo) * share).min(hi)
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
pub(crate) fn count(rng: &mut Rng, mentioned: &[i128], most: u64) -> u64 {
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
pub(crate) const MIX: &[char] = &[
    'a', 'Z', ' ', '\t', '\n', '\r', '\0', 'é', 'e', '\u{301}', 'ß', 'İ', 'Σ', 'ς', 'ǅ', '中', '😀', '👩', '\u{200D}',
    '\u{3000}', '\u{85}', '\u{A0}', '\u{200B}', '\u{2028}', '\u{FEFF}', '\u{7F}', '\u{1}', '"', '\'', '\\', '{', '}',
    '#', '-', '/', '%', '٣',
];

const SEPARATORS: &[&str] = &[" ", ",", "\n", "-", ".", "/", ":", ", "];

/// The most characters of a text drawn for its length.
pub(crate) const LONGEST: u64 = 1000;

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

/// `t` with a size in `lo..=hi`: the least or the most now and then, else its own or the end closest to that. It is cut, or
/// goes on with a word over and over. Where the most is beyond [`LONGEST`], that is the most, or `lo` if this is more.
pub fn sized(rng: &mut Rng, t: &str, lo: u64, hi: u64) -> String {
    let has = t.chars().count() as u64;
    let n = fitted(rng, has, lo, hi);
    let kept = t.chars().take(usize::try_from(n).unwrap_or(usize::MAX));
    if n <= has {
        return kept.collect();
    }
    let more = usize::try_from(n - has).unwrap_or(0);
    kept.chain(word(rng).chars().cycle().take(more)).collect()
}

/// What a size of `has` becomes in `lo..=hi`.
fn fitted(rng: &mut Rng, has: u64, lo: u64, hi: u64) -> u64 {
    let hi = hi.min(lo.max(LONGEST));
    match rng.below(8) {
        0 => lo,
        1 => hi,
        _ => has.clamp(lo, hi),
    }
}

/// So many bytes: all 0, all 255, or any.
pub fn bytes(rng: &mut Rng, size: u64) -> Vec<u8> {
    let alike = match rng.below(8) {
        0 => Some(0),
        1 => Some(u8::MAX),
        _ => None,
    };
    (0..size).map(|_| alike.unwrap_or_else(|| byte(rng))).collect()
}

fn byte(rng: &mut Rng) -> u8 {
    u8::try_from(rng.below(256)).unwrap_or(0)
}

/// `b` with a size in `lo..=hi`, as [`sized`] does it: cut, or it goes on with one to eight bytes over and over.
pub fn sized_bytes(rng: &mut Rng, b: &[u8], lo: u64, hi: u64) -> Vec<u8> {
    let n = usize::try_from(fitted(rng, b.len() as u64, lo, hi)).unwrap_or(usize::MAX);
    if n <= b.len() {
        return b[..n].to_vec();
    }
    let more: Vec<u8> = (0..1 + rng.below(8)).map(|_| byte(rng)).collect();
    b.iter().chain(more.iter().cycle()).take(n).copied().collect()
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
