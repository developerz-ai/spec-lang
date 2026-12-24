//! Lengths of time.

use super::data::{AsData, Data};
use super::{Int, Show, int};

/// Nanoseconds, positive or negative.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Time(pub Int);

/// The units of a literal, the longest first, in nanoseconds.
const UNITS: [(&str, Int); 7] = [
    ("d", 86_400_000_000_000),
    ("h", 3_600_000_000_000),
    ("min", 60_000_000_000),
    ("s", 1_000_000_000),
    ("ms", 1_000_000),
    ("us", 1_000),
    ("ns", 1),
];

impl Time {
    /// `90s`, as a literal has it.
    pub fn read(text: &str) -> Option<Time> {
        let (count, unit) = text.split_at(text.find(|c: char| c.is_ascii_alphabetic())?);
        let (_, size) = UNITS.iter().find(|(name, _)| *name == unit)?;
        int::read(count)?.checked_mul(*size).map(Time)
    }
}

/// Its nanoseconds; from outside also `90s`.
impl AsData for Time {
    fn to_data(&self) -> Data {
        Data::Time(self.0)
    }
    fn from_data(d: &Data) -> Option<Self> {
        match d {
            Data::Time(t) => Some(Time(*t)),
            Data::Text(t) => Time::read(t),
            _ => None,
        }
    }
}

/// In the longest unit that divides it: `10min`, `-90s`, `0s`.
impl Show for Time {
    fn show(&self) -> String {
        let whole = UNITS.iter().find(|(_, size)| self.0 % size == 0);
        match whole {
            Some((unit, size)) if self.0 != 0 => format!("{}{unit}", self.0 / size),
            _ => "0s".into(),
        }
    }
}
