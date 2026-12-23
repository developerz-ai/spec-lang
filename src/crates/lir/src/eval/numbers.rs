//! The numbers a draw leans on. Those of one kind lean on each other, two kinds never (`README.md`, "Near a known
//! number"): whole numbers and words, lengths of time, dates, amounts, floats.

use super::value::Value;
use crate::ty::DTy;
use spec_lang_ir::Mentions;
use spec_lang_ir::num::{F64, Num, Ratio};

#[derive(Clone, Copy, Debug)]
pub struct Whole(pub i128);

/// A length of time, in nanoseconds.
#[derive(Clone, Copy, Debug)]
pub struct Nanos(pub i128);

/// A day of the calendar, in days from 1970-01-01.
#[derive(Clone, Copy, Debug)]
pub struct Day(pub i128);

/// Whether a number stands at `ty` itself; one behind a name or a claim stands at what is inside it too.
pub fn is_number(ty: &DTy) -> bool {
    matches!(
        ty,
        DTy::Int
            | DTy::Word(_)
            | DTy::Range { .. }
            | DTy::Between { .. }
            | DTy::Time
            | DTy::Date
            | DTy::Decimal { .. }
            | DTy::Exact
            | DTy::Float
            | DTy::FloatRange { .. }
            | DTy::Qty(..)
    )
}

/// `units` of the last of `digits` after the point.
pub fn of_units(units: i128, digits: u32) -> Option<Ratio> {
    Num { scale: i32::try_from(digits).ok()?, ..Num::from(units) }.ratio().ok()
}

pub trait Number: Copy {
    fn of(v: &Value<'_>) -> Option<Self>;
    /// Those the check mentions.
    fn mentioned(m: &Mentions) -> Vec<Self>;
}

impl Number for Whole {
    fn of(v: &Value<'_>) -> Option<Whole> {
        if let Value::Int(n) | Value::Word(_, n) = v { Some(Whole(*n)) } else { None }
    }
    fn mentioned(m: &Mentions) -> Vec<Whole> {
        m.ints.iter().copied().map(Whole).collect()
    }
}

impl Number for Nanos {
    fn of(v: &Value<'_>) -> Option<Nanos> {
        if let Value::Time(n) = v { Some(Nanos(*n)) } else { None }
    }
    fn mentioned(m: &Mentions) -> Vec<Nanos> {
        m.times.iter().copied().map(Nanos).collect()
    }
}

impl Number for Day {
    fn of(v: &Value<'_>) -> Option<Day> {
        if let Value::Date(n) = v { Some(Day(*n)) } else { None }
    }
    fn mentioned(m: &Mentions) -> Vec<Day> {
        m.dates.iter().map(|d| Day(d.days())).collect()
    }
}

/// An amount, whatever its digits and its currency.
impl Number for Ratio {
    fn of(v: &Value<'_>) -> Option<Ratio> {
        match v {
            Value::Decimal(units, digits) => of_units(*units, *digits),
            Value::Exact(x) => Some(*x),
            Value::Qty(x, _) => Ratio::of(x),
            _ => None,
        }
    }
    /// Any number written without a unit may be one, whole ones last.
    fn mentioned(m: &Mentions) -> Vec<Ratio> {
        m.decimals.iter().copied().chain(m.ints.iter().copied().map(Ratio::from)).collect()
    }
}

/// Nothing is near what is not finite.
impl Number for F64 {
    fn of(v: &Value<'_>) -> Option<F64> {
        match v.bare() {
            Value::Float(x) if x.get().is_finite() => Some(x),
            _ => None,
        }
    }
    fn mentioned(m: &Mentions) -> Vec<F64> {
        Ratio::mentioned(m).into_iter().map(|x| F64::ratio(x.num(), x.den())).collect()
    }
}

/// A number with a neighbour on each side. `None`: beyond 128 bits.
pub trait Steps: Number {
    fn less(self, by: Self) -> Option<Self>;
    fn more(self, by: Self) -> Option<Self>;
    fn times(self, n: i128) -> Option<Self>;
}

impl Steps for Whole {
    fn less(self, by: Whole) -> Option<Whole> {
        self.0.checked_sub(by.0).map(Whole)
    }
    fn more(self, by: Whole) -> Option<Whole> {
        self.0.checked_add(by.0).map(Whole)
    }
    fn times(self, n: i128) -> Option<Whole> {
        self.0.checked_mul(n).map(Whole)
    }
}

impl Steps for Nanos {
    fn less(self, by: Nanos) -> Option<Nanos> {
        self.0.checked_sub(by.0).map(Nanos)
    }
    fn more(self, by: Nanos) -> Option<Nanos> {
        self.0.checked_add(by.0).map(Nanos)
    }
    fn times(self, n: i128) -> Option<Nanos> {
        self.0.checked_mul(n).map(Nanos)
    }
}

impl Steps for Ratio {
    fn less(self, by: Ratio) -> Option<Ratio> {
        self.sub(by).ok()
    }
    fn more(self, by: Ratio) -> Option<Ratio> {
        self.add(by).ok()
    }
    fn times(self, n: i128) -> Option<Ratio> {
        self.mul(Ratio::from(n)).ok()
    }
}
