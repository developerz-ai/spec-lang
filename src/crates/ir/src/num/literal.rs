//! A number as written.

use super::{ArithError, Currency, F64, Ratio, UnitLit, Word, units};

/// A number literal, exact and as written: `mant / 10^scale`, then its suffix. `19.99USD` is `(1999, 2, Money(USD))`,
/// `1e300` is `(1, -300, None)`. A sign is not part of a literal.
///
/// `==` compares what was written: `1.0`, `1.00` and `1` are three literals. Their values are [`Num::ratio`].
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Num {
    pub mant: i128,
    /// Digits after the point, less the exponent.
    pub scale: i32,
    pub suffix: Suffix,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Suffix {
    None,
    /// `70%` is 0.70.
    Percent,
    /// `B KiB MiB GiB`: times 2 to this power (0, 10, 20, 30). Scales, carries no unit.
    Bytes(u32),
    /// `ns us ms s min h d`: nanoseconds in one.
    Time(i128),
    Money(Currency),
    /// `1u64`.
    Word(Word),
    Unit(UnitLit),
}

/// Why a text is no number, or no unit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NumError {
    /// Not in the form of the grammar, or not a product of units.
    Malformed,
    UnknownSuffix {
        suffix: String,
        /// The one symbol it is likely to stand for.
        nearest: Option<String>,
    },
    /// Its digits are past 128 bits, or an exponent is out of reach.
    TooLarge,
}

/// All a unit can be refused for is size.
impl From<ArithError> for NumError {
    fn from(_: ArithError) -> NumError {
        NumError::TooLarge
    }
}

/// A whole number without a suffix.
impl From<i128> for Num {
    fn from(mant: i128) -> Num {
        Num { mant, scale: 0, suffix: Suffix::None }
    }
}

impl Num {
    /// Reads one `NUM` of the grammar (`docs/idea/25-grammar.md`), and nothing beside it.
    pub fn parse(text: &str) -> Result<Num, NumError> {
        if let Some(hex) = text.strip_prefix("0x")
            && hex.starts_with(|c: char| c.is_ascii_hexdigit() || c == '_')
        {
            return Ok(Num { mant: integer(hex, 16)?, scale: 0, suffix: Suffix::None });
        }
        if !text.starts_with(digit) {
            return Err(NumError::Malformed);
        }
        let (whole, rest) = split(text, |c| digit(c) || c == '_');
        let (fraction, rest) = match rest.strip_prefix('.') {
            Some(after) if after.starts_with(digit) => split(after, digit),
            Some(_) => return Err(NumError::Malformed),
            None => ("", rest),
        };
        let (exponent, rest) = rest.strip_prefix('e').and_then(exponent).unwrap_or(("0", rest));
        if !is_suffix(rest) {
            return Err(NumError::Malformed);
        }
        let suffix = units::suffix(rest)?;
        let mant = integer(&format!("{whole}{fraction}"), 10)?;
        let exponent: i64 = exponent.parse().map_err(|_| NumError::TooLarge)?;
        let scale = i64::try_from(fraction.len()).ok().and_then(|digits| digits.checked_sub(exponent));
        let scale = scale.and_then(|scale| i32::try_from(scale).ok()).ok_or(NumError::TooLarge)?;
        Ok(Num { mant, scale, suffix })
    }

    /// The exact value: of a time in nanoseconds, of a byte size in bytes, of money in its currency (not in cents),
    /// of any other unit in base units.
    pub fn ratio(&self) -> Result<Ratio, ArithError> {
        let (factor, offset) = match &self.suffix {
            Suffix::None | Suffix::Money(_) | Suffix::Word(_) => (Ratio::ONE, None),
            Suffix::Percent => (Ratio::new(1, 100)?, None),
            Suffix::Bytes(power) => (Ratio::from(2).pow((*power).into())?, None),
            Suffix::Time(nanos) => (Ratio::from(*nanos), None),
            Suffix::Unit(unit) => (unit.factor, unit.offset),
        };
        let value = Ratio::decimal(self.mant, self.scale, factor)?;
        offset.map_or(Ok(value), |offset| value.add(offset))
    }

    /// The number an `Int`, a word or a `Time` keeps: a count, bytes, nanoseconds, or base units where a unit's factor
    /// is whole. Anything else is [`ArithError::Inexact`]: money, a percent, and a number with digits after the point,
    /// also `5.0`. Only a `Time` may be written in parts: `1.5h`.
    pub fn whole(&self) -> Result<i128, ArithError> {
        // `48h`, `7`: a count of something whole needs no fraction. A rule that runs asks for the same ones again and again.
        let one = match self.suffix {
            Suffix::None | Suffix::Word(_) => Some(1),
            Suffix::Time(nanos) => Some(nanos),
            Suffix::Percent | Suffix::Money(_) | Suffix::Bytes(_) | Suffix::Unit(_) => None,
        };
        if let Some(n) = one.filter(|_| self.scale == 0).and_then(|one| self.mant.checked_mul(one)) {
            return Ok(n);
        }
        let whole = match &self.suffix {
            Suffix::Time(_) => true,
            Suffix::None | Suffix::Bytes(_) | Suffix::Word(_) => self.scale <= 0,
            Suffix::Unit(unit) => self.scale <= 0 && unit.whole(),
            Suffix::Percent | Suffix::Money(_) => false,
        };
        if whole { self.ratio()?.exactly(0) } else { Err(ArithError::Inexact) }
    }

    /// The `Float` nearest to the exact value, a half to the even one: one rounding, not one for each step.
    pub fn float(&self) -> Result<F64, ArithError> {
        let x = match &self.suffix {
            Suffix::None => F64::decimal(self.mant, self.scale),
            Suffix::Unit(unit) if unit.factor == Ratio::ONE && unit.offset.is_none() => {
                F64::decimal(self.mant, self.scale)
            }
            _ => {
                let value = self.ratio()?;
                F64::ratio(value.num(), value.den())
            }
        };
        if x.get().is_finite() { Ok(x) } else { Err(ArithError::TooLarge) }
    }
}

fn digit(c: char) -> bool {
    c.is_ascii_digit()
}

/// The longest start of `text` made of such characters, and what is left.
fn split(text: &str, take: impl Fn(char) -> bool) -> (&str, &str) {
    text.split_at(text.find(|c| !take(c)).unwrap_or(text.len()))
}

/// What stands behind an `e`: `-?[0-9]+` and what is left, or no exponent.
fn exponent(text: &str) -> Option<(&str, &str)> {
    let (digits, rest) = split(text.strip_prefix('-').unwrap_or(text), digit);
    (!digits.is_empty()).then(|| (&text[..text.len() - rest.len()], rest))
}

/// `([°µμ]?[A-Za-z][A-Za-z0-9]*|%)?`.
fn is_suffix(text: &str) -> bool {
    let letters = text.strip_prefix(['°', 'µ', 'μ']).unwrap_or(text);
    text.is_empty()
        || text == "%"
        || letters.starts_with(|c: char| c.is_ascii_alphabetic()) && letters.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// Digits, with `_` anywhere among them.
fn integer(digits: &str, radix: u32) -> Result<i128, NumError> {
    let digits = digits.replace('_', "");
    if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
        return Err(NumError::Malformed);
    }
    i128::from_str_radix(&digits, radix).map_err(|_| NumError::TooLarge)
}
