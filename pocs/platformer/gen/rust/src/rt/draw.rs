//! What the draws of a check lean on, and the values of the types every program has. The engine's, draw for draw: the
//! same seed gives its inputs (`src/crates/lir/README.md` of spec-lang, Generation).

use super::close::Close;
use super::program::Program;
use super::rng::Rng;
use super::{Int, R};
use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

/// Some of the values that were seen.
pub type Of<P, T> = fn(&Seen<<P as Program>::Typed>) -> &[T];

/// Tries per value before a claim counts as unmet.
pub const TRIES: u32 = 400;
/// With how many sets of its other parameters a law is asked.
pub const SETS: usize = 8;

/// A trace that has so many steps gets no further choice.
pub(super) const LONG: usize = 2_000;
/// How many values of recursive types are drawn one inside the other; the next has none in it.
const LEVELS: u32 = 5;

/// Unicode space, controls, astral characters, letters that change size or shape in another case, marks that join the
/// letter before them, and what a shell or a string literal reads as its own.
pub const MIX: &[char] = &[
    'a', 'Z', ' ', '\t', '\n', '\r', '\0', 'é', 'e', '\u{301}', 'ß', 'İ', 'Σ', 'ς', 'ǅ', '中', '😀', '👩', '\u{200D}',
    '\u{3000}', '\u{85}', '\u{A0}', '\u{200B}', '\u{2028}', '\u{FEFF}', '\u{7F}', '\u{1}', '"', '\'', '\\', '{', '}',
    '#', '-', '/', '%', '٣',
];

/// Values by the type they stand at, in the order they were seen. One under a label is among them only for a place that
/// is under it too.
#[derive(Clone, Debug, Default)]
pub struct Seen<T> {
    /// The labels of the place they are for: 1 is `@pii`, 2 `@secret`, 3 both.
    under: usize,
    /// Those that stand at `Int` or at a range.
    pub ints: Vec<Int>,
    /// Those that stand at `Text`.
    pub texts: Vec<String>,
    /// Those of each type of which a value may be drawn again.
    pub of: T,
}

impl<T: Default> Seen<T> {
    /// None yet, for a place under each set of labels, each at its number.
    fn none(sets: usize) -> Vec<Self> {
        (0..sets).map(|under| Seen { under, ..Seen::default() }).collect()
    }
}

impl<T> Seen<T> {
    /// Whether the place has all of `labels`.
    pub fn knows(&self, labels: usize) -> bool {
        labels | self.under == self.under
    }
}

/// What a place under each set of labels sees of what `shown` shows.
pub fn sights<P: Program>(shown: impl Fn(&mut Seen<P::Typed>)) -> Vec<Seen<P::Typed>> {
    let mut sights = Seen::none(P::SETS);
    sights.iter_mut().for_each(shown);
    sights
}

/// What a check and all it reaches is written with.
#[derive(Debug)]
pub struct Mentions<P: Program> {
    pub ints: &'static [Int],
    /// Lengths of time, in nanoseconds.
    pub times: &'static [Int],
    /// Dates, in days from 1970-01-01.
    pub dates: &'static [Int],
    /// Addresses.
    pub urls: &'static [&'static str],
    /// Every other number, as a numerator and a denominator.
    pub fractions: &'static [(Int, Int)],
    pub texts: &'static [&'static str],
    /// Shows every value that stands in the constants.
    pub consts: fn(&mut P, &mut Seen<P::Typed>) -> R<()>,
}

impl<P: Program> Mentions<P> {
    pub const NONE: Self =
        Mentions { ints: &[], times: &[], dates: &[], urls: &[], fractions: &[], texts: &[], consts: |_, _| Ok(()) };
}

thread_local! {
    /// The values in the constants of the check that asked last, by the function that shows them.
    static CONSTANTS: RefCell<Option<(usize, Rc<dyn Any>)>> = const { RefCell::new(None) };
}

/// What `shown` shows. Constants stay as they are, so one walk through them does for all the draws of a check.
fn constants<P: Program>(m: &mut P, shown: fn(&mut P, &mut Seen<P::Typed>) -> R<()>) -> R<Rc<Vec<Seen<P::Typed>>>> {
    let by = shown as usize;
    let kept = CONSTANTS.with_borrow(|kept| kept.as_ref().filter(|(of, _)| *of == by).map(|(_, seen)| seen.clone()));
    if let Some(Ok(seen)) = kept.map(Rc::downcast) {
        return Ok(seen);
    }
    let mut seen = Seen::none(P::SETS);
    seen.iter_mut().try_for_each(|seen| shown(m, seen))?;
    let seen = Rc::new(seen);
    CONSTANTS.set(Some((by, seen.clone())));
    Ok(seen)
}

/// A number with others beside it. `None`: past what the type holds.
pub trait Near: Copy {
    fn less(self, by: Self) -> Option<Self>;
    fn more(self, by: Self) -> Option<Self>;
    fn times(self, n: Int) -> Option<Self>;
}

impl Near for Int {
    fn less(self, by: Int) -> Option<Int> {
        self.checked_sub(by)
    }

    fn more(self, by: Int) -> Option<Int> {
        self.checked_add(by)
    }

    fn times(self, n: Int) -> Option<Int> {
        self.checked_mul(n)
    }
}

/// The draws of one call, one start world, one run or one set of a law's parameters.
#[derive(Debug)]
pub struct Draw<'a, P: Program> {
    pub rng: &'a mut Rng,
    pub mentions: &'a Mentions<P>,
    /// The call that a trace with planned faults began with: its arguments stand for what is drawn for a law.
    pub call: Option<&'a P::Event>,
    /// What the call of a close trace is about.
    pub close: Option<&'a mut Close<P>>,
    /// The values in reach, for each set of labels.
    there: Vec<Seen<P::Typed>>,
    /// What was drawn so far, for each set of labels.
    drawn: Vec<Seen<P::Typed>>,
    /// The labels of the place that is drawn for.
    under: usize,
    /// How many more recursive types may nest here.
    left: u32,
    /// How many collections this is in.
    inside: u32,
}

impl<'a, P: Program> Draw<'a, P> {
    pub fn new(rng: &'a mut Rng, mentions: &'a Mentions<P>, there: Vec<Seen<P::Typed>>) -> Self {
        let drawn = Seen::none(P::SETS);
        Draw { rng, mentions, call: None, close: None, there, drawn, under: 0, left: LEVELS, inside: 0 }
    }

    /// Goes to a place with these labels beside those around it; gives what [`Draw::come_from`] takes.
    pub fn go_under(&mut self, labels: usize) -> usize {
        let around = self.under;
        self.under = around | labels;
        around
    }

    pub fn come_from(&mut self, around: usize) {
        self.under = around;
    }

    /// Has `put` add the value of this place to those that were drawn.
    pub fn keep(&mut self, put: impl FnMut(&mut Seen<P::Typed>)) {
        let under = self.under;
        self.drawn.iter_mut().filter(|seen| seen.knows(under)).for_each(put);
    }

    /// A value that is there already, of the type whose values `of` gives: in the world, drawn a moment ago, or a
    /// constant.
    pub fn again<T: Clone>(&mut self, m: &mut P, of: fn(&P::Typed) -> &[T]) -> R<Option<T>> {
        let way = self.rng.below(8);
        if way > 4 {
            return Ok(None);
        }
        if way == 4 {
            let seen = constants(m, self.mentions.consts)?;
            return Ok(self.rng.pick(of(&seen[self.under].of)).cloned());
        }
        let there = of(&self.there[self.under].of);
        if way < 3 && !there.is_empty() {
            return Ok(self.rng.pick(there).cloned());
        }
        let drawn = of(&self.drawn[self.under].of);
        let Some(last) = drawn.last().filter(|_| way > 1) else { return Ok(None) };
        Ok(if self.rng.chance(1, 2) { Some(last.clone()) } else { self.rng.pick(drawn).cloned() })
    }

    /// Whether a state of a start world stays as it is in the initial one.
    pub fn keeps(&mut self) -> bool {
        self.rng.chance(1, 2)
    }

    /// Which of the `n` fields of a record that is there already is drawn anew; `None`: it stays as it is.
    pub fn other_field(&mut self, n: u64) -> Option<u64> {
        if n == 0 || self.rng.chance(1, 2) { None } else { Some(self.rng.below(n)) }
    }

    /// Whether this is inside no value of a recursive type.
    pub fn outside(&self) -> bool {
        self.left == LEVELS
    }

    /// Whether what may end here has to.
    pub fn ended(&self) -> bool {
        self.left == 0
    }

    /// Goes into a value of a recursive type; gives what [`Draw::leave`] takes.
    pub fn enter(&mut self) -> u32 {
        let around = self.left;
        self.left = around.saturating_sub(1);
        around
    }

    pub fn leave(&mut self, around: u32) {
        self.left = around;
    }

    /// Goes into a collection; gives how many items it has. [`Draw::close`] leaves it.
    pub fn open(&mut self) -> u64 {
        // The most items, by how many collections and values of recursive types it is in.
        let most = match self.inside + (LEVELS - self.left) {
            0 => 40,
            1 => 8,
            2 => 3,
            _ => 2,
        };
        self.enclose();
        self.size(most)
    }

    /// Goes into a collection whose size is known; [`Draw::close`] leaves it too.
    pub fn enclose(&mut self) {
        self.inside += 1;
    }

    pub fn close(&mut self) {
        self.inside = self.inside.saturating_sub(1);
    }

    /// Few most of the time, sometimes near a number the program mentions; at most `most`.
    pub fn size(&mut self, most: u64) -> u64 {
        let n = match self.rng.below(16) {
            0..2 => 0,
            2..5 => 1,
            5..8 => 2,
            8..10 => 3,
            10..13 => 4 + self.rng.below(5),
            13 => 9 + self.rng.below(32),
            _ => {
                let sizes = self.mentions.ints.iter().filter_map(|n| u64::try_from(*n).ok());
                let sizes: Vec<u64> = sizes.filter(|n| (2..=most).contains(n)).collect();
                match self.rng.pick(&sizes) {
                    Some(n) => n + self.rng.below(3) - 1,
                    None => 4 + self.rng.below(5),
                }
            }
        };
        n.min(most)
    }

    /// A number the program mentions, one `of` the world, or one of those drawn a moment ago.
    pub fn known<T: Copy>(&mut self, mentioned: &[T], of: Of<P, T>) -> Option<T> {
        let from = [mentioned, of(&self.there[self.under]), of(&self.drawn[self.under])];
        let first = [0, 0, 1, 2][self.rng.count(4)];
        let numbers = (first..first + 3).map(|i| from[i % 3]).find(|numbers| !numbers.is_empty())?;
        self.rng.pick(numbers).copied()
    }

    /// A number a program may treat in a way of its own: one that is known, one a `step` beside it, a multiple, a
    /// distance.
    pub fn near<T: Near>(&mut self, mentioned: &[T], of: Of<P, T>, step: T) -> Option<T> {
        let n = self.known(mentioned, of)?;
        match self.rng.below(8) {
            0 => n.less(self.known(mentioned, of)?),
            1 => n.times(self.rng.between(2, 50)),
            2..5 => Some(n),
            5 => n.less(step),
            _ => n.more(step),
        }
    }

    fn near_int(&mut self) -> Option<Int> {
        self.near(self.mentions.ints, |seen| &seen.ints, 1)
    }

    /// A small number, one of any magnitude, one where a machine word breaks, one near a known one.
    pub fn int(&mut self) -> Int {
        /// Where a machine word or a double breaks.
        const EDGES: &[Int] = &[1 << 7, 1 << 8, 1 << 15, 1 << 16, 1 << 31, 1 << 32, 1 << 53, 1 << 63, 1 << 64];
        match self.rng.below(16) {
            0..5 => self.rng.between(0, 10),
            5..7 => self.rng.between(-10, -1),
            7 => self.rng.between(11, 100),
            8..10 => self.magnitude(),
            10 => {
                let edge = self.rng.pick(EDGES).copied().unwrap_or(0) + self.rng.between(-1, 1);
                if self.rng.chance(1, 3) { -edge } else { edge }
            }
            _ => match self.near_int() {
                Some(n) => n,
                None => self.magnitude(),
            },
        }
    }

    /// Of a length in bits drawn first; one in four is negative.
    pub fn magnitude(&mut self) -> Int {
        let n = self.of_bits(63);
        if self.rng.chance(1, 4) { -n } else { n }
    }

    /// A number above zero of at most `most` bits, each length as likely.
    fn of_bits(&mut self, most: u64) -> Int {
        let top = 1 << self.rng.below(most);
        self.rng.between(top, 2 * top - 1)
    }

    /// A number of `lo..=hi`.
    pub fn range(&mut self, lo: Int, hi: Int) -> Int {
        self.range_near(lo, hi, Self::near_int)
    }

    /// A number of `lo..=hi`: an end, one beside an end, one `near` a known one, one of any distance from the end closest
    /// to zero, or any.
    pub fn range_near(&mut self, lo: Int, hi: Int, near: impl FnOnce(&mut Self) -> Option<Int>) -> Int {
        let n = match self.rng.below(16) {
            0..3 => self.rng.pick(&[lo, hi, lo.saturating_add(1), hi.saturating_sub(1)]).copied(),
            3..7 => near(self),
            7..10 => {
                let bits = u64::from(128 - hi.abs_diff(lo).leading_zeros()).clamp(1, 126);
                let away = self.of_bits(bits);
                Some(if hi <= 0 { hi.saturating_sub(away) } else { lo.max(0).saturating_add(away) })
            }
            _ => None,
        };
        match n {
            Some(n) if lo <= n && n <= hi => n,
            _ => self.rng.between(lo, hi),
        }
    }

    /// A text that is known and that `fits`: one the check mentions, one in reach or one drawn a moment ago.
    pub fn known_text(&mut self, fits: impl Fn(&str) -> bool) -> Option<String> {
        let known: Vec<&str> = match self.rng.below(16) {
            0..3 => self.mentions.texts.to_vec(),
            3 => self.there[self.under].texts.iter().map(String::as_str).collect(),
            4 => self.drawn[self.under].texts.iter().map(String::as_str).collect(),
            _ => Vec::new(),
        };
        let known: Vec<&str> = known.into_iter().filter(|t| fits(t)).collect();
        self.rng.pick(&known).map(|t| (*t).to_string())
    }

    /// A word, printable ASCII, `MIX`, nothing, one of a length the program mentions, one it mentions, alone or between
    /// words, or one near a known one.
    pub fn text(&mut self) -> String {
        const SEPARATORS: &[&str] = &[" ", ",", "\n", "-", ".", "/", ":", ", "];
        match self.rng.below(16) {
            0..3 => self.word(),
            3..5 => {
                let n = self.rng.below(13);
                (0..n).map(|_| char::from(u8::try_from(32 + self.rng.below(95)).unwrap_or(b' '))).collect()
            }
            5..8 => {
                let n = self.rng.below(9);
                (0..n).map(|_| *self.rng.pick(MIX).unwrap_or(&' ')).collect()
            }
            8 => String::new(),
            9..11 => {
                let n = usize::try_from(self.size(1000)).unwrap_or(0);
                self.word().chars().cycle().take(n).collect()
            }
            11..14 => {
                let mentioned = if self.rng.chance(1, 4) { None } else { self.rng.pick(self.mentions.texts) };
                let between = mentioned.or_else(|| self.rng.pick(SEPARATORS)).copied().unwrap_or(" ");
                let n = 1 + self.rng.below(4);
                let words: Vec<String> =
                    (0..n).map(|_| if self.rng.chance(1, 3) { String::new() } else { self.word() }).collect();
                if words.len() == 1 { between.to_string() } else { words.join(between) }
            }
            _ => {
                let (there, drawn) = (&self.there[self.under].texts, &self.drawn[self.under].texts);
                match self.rng.pick(if there.is_empty() { drawn } else { there }) {
                    Some(t) => like(self.rng, t),
                    None => self.word(),
                }
            }
        }
    }

    /// `t` with a size in `lo..=hi`: the least or the most now and then, else its own or the end closest to that. It is
    /// cut, or goes on with a word over and over. Of 1000 at most, unless the least is more.
    pub fn sized(&mut self, t: &str, lo: u64, hi: u64) -> String {
        let has = t.chars().count() as u64;
        let n = self.fitted(has, lo, hi);
        let kept = t.chars().take(usize::try_from(n).unwrap_or(usize::MAX));
        if n <= has {
            return kept.collect();
        }
        let more = usize::try_from(n - has).unwrap_or(0);
        kept.chain(self.word().chars().cycle().take(more)).collect()
    }

    /// What a size of `has` becomes in `lo..=hi`: as [`Draw::sized`] says.
    pub fn fitted(&mut self, has: u64, lo: u64, hi: u64) -> u64 {
        let hi = hi.min(lo.max(1000));
        match self.rng.below(8) {
            0 => lo,
            1 => hi,
            _ => has.clamp(lo, hi),
        }
    }

    fn word(&mut self) -> String {
        const WORD: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789-ABZ";
        let n = 1 + self.rng.below(8);
        (0..n).map(|_| char::from(*self.rng.pick(WORD).unwrap_or(&b'a'))).collect()
    }
}

/// `t` with every ASCII letter in the other case, with one character more, or with one less.
fn like(rng: &mut Rng, t: &str) -> String {
    match rng.below(4) {
        0..2 => {
            let other = |c: char| if c.is_ascii_lowercase() { c.to_ascii_uppercase() } else { c.to_ascii_lowercase() };
            t.chars().map(other).collect()
        }
        2 => format!("{t}{}", rng.pick(&[' ', 'a', '0']).unwrap_or(&' ')),
        _ => {
            let mut shorter = t.to_string();
            shorter.pop();
            shorter
        }
    }
}
