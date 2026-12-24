//! What a passing check saw, in 16 hex digits: the hash and the lines it is
//! made of (`scripts/corpus/README.md`, "The digest"). Values come here as
//! text: the engine and the LIR evaluator each print their own, so equal
//! digests are two answers that agree and not one answer used twice.

use std::fmt;
use std::num::ParseIntError;
use std::str::FromStr;

/// The lines of one run, in the order the run gave them. Runs that finish on
/// several threads each keep theirs until [`Digest::add`] takes them in order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Record(String);

impl Record {
    /// What a step, a row or a trace's call gave.
    pub fn line(&mut self, shown: &str) {
        self.0.push_str(shown);
        self.0.push('\n');
    }

    /// A parameter and its argument, or a state and its value.
    pub fn value(&mut self, name: &str, shown: &str) {
        self.0.push_str(name);
        self.0.push_str(" = ");
        self.line(shown);
    }
}

/// FNV-1a, 64 bits, over the bytes of records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Digest(u64);

impl Digest {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0100_0000_01b3;

    pub fn add(&mut self, record: &Record) {
        self.part(&record.0);
    }

    /// Goes on with a part of a line. Whoever has the digest up to there need not have the text again.
    pub fn part(&mut self, text: &str) {
        self.0 = text.bytes().fold(self.0, |h, b| (h ^ u64::from(b)).wrapping_mul(Self::PRIME));
    }
}

impl Default for Digest {
    fn default() -> Self {
        Digest(Self::OFFSET)
    }
}

impl From<&Record> for Digest {
    fn from(record: &Record) -> Self {
        let mut digest = Digest::default();
        digest.add(record);
        digest
    }
}

/// As it is printed.
impl FromStr for Digest {
    type Err = ParseIntError;

    fn from_str(text: &str) -> Result<Self, ParseIntError> {
        u64::from_str_radix(text, 16).map(Digest)
    }
}

impl fmt::Display for Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:016x}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(f: impl FnOnce(&mut Record)) -> Record {
        let mut r = Record::default();
        f(&mut r);
        r
    }

    /// The vectors of `scripts/corpus/README.md`.
    #[test]
    fn the_documented_lines_give_the_documented_digests() {
        let of = |f: fn(&mut Record)| Digest::from(&record(f)).to_string();
        assert_eq!(of(|_| {}), "cbf29ce484222325");
        assert_eq!(of(|r| r.line("true")), "8c178da7271cb65d");
        let run = |r: &mut Record| {
            r.value("n", "2");
            r.line("fail Missing");
            r.value("board.next_no", "3");
        };
        assert_eq!(of(run), "ac781f2d3272f319");
        assert_eq!(of(|r| r.value("t", "\"é😀\"")), "c3246ce1a0f63f07");
    }

    #[test]
    fn records_taken_one_by_one_are_one_text() {
        let (a, b) = (record(|r| r.line("a")), record(|r| r.value("b", "1")));
        let mut digest = Digest::default();
        digest.add(&a);
        digest.add(&b);
        let both = record(|r| {
            r.line("a");
            r.value("b", "1");
        });
        assert_eq!(digest, Digest::from(&both));
        assert_ne!(digest, Digest::from(&a));
        let mut parts = Digest::default();
        for part in ["a\nb", "", " = 1\n"] {
            parts.part(part);
        }
        assert_eq!(parts, digest);
    }
}
