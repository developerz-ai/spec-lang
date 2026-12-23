//! The numbers a draw leans on. Those of one kind lean on each other, two kinds never: a whole number says nothing of
//! how long something takes. An amount is one whatever its digits and its currency.

use spec_lang_engine::Value;
use spec_lang_ir::num::{F64, Ratio};
use spec_lang_ir::{Date, Mentions, Ty};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Whole(pub(crate) i128);

/// A length of time, in nanoseconds.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Nanos(pub(crate) i128);

/// Numbers by kind, each in the order it came.
#[derive(Clone, Debug, Default)]
pub(crate) struct Numbers {
    ints: Vec<Whole>,
    times: Vec<Nanos>,
    dates: Vec<Date>,
    amounts: Vec<Ratio>,
    floats: Vec<F64>,
}

impl Numbers {
    /// What a check mentions: an amount and a float may be any number written without a unit, whole ones last.
    pub(crate) fn mentioned(m: &Mentions) -> Numbers {
        let amounts: Vec<Ratio> = m.decimals.iter().copied().chain(m.ints.iter().map(|n| Ratio::from(*n))).collect();
        Numbers {
            ints: m.ints.iter().map(|n| Whole(*n)).collect(),
            times: m.times.iter().map(|n| Nanos(*n)).collect(),
            dates: m.dates.clone(),
            floats: amounts.iter().map(|x| F64::ratio(x.num(), x.den())).collect(),
            amounts,
        }
    }

    pub(crate) fn add(&mut self, v: &Value) {
        self.ints.extend(Whole::of(v));
        self.times.extend(Nanos::of(v));
        self.dates.extend(<Date as Number>::of(v));
        self.amounts.extend(Ratio::of(v));
        self.floats.extend(F64::of(v));
    }
}

/// Whether a number, or a day, stands at `ty` itself; one behind a name or a claim stands at what is inside it too.
pub(crate) fn is_number(ty: &Ty) -> bool {
    matches!(ty, Ty::Int | Ty::Word(_) | Ty::Time | Ty::Date | Ty::Range(_) | Ty::Decimal(_) | Ty::Float | Ty::Qty(..))
}

/// `units` of the last of `digits` after the point.
pub(crate) fn of_units(units: i128, digits: u32) -> Option<Ratio> {
    Ratio::new(units, 10i128.checked_pow(digits)?).ok()
}

pub(crate) trait Number: Copy {
    fn of(v: &Value) -> Option<Self>;
    fn among(numbers: &Numbers) -> &[Self];
}

impl Number for Whole {
    fn of(v: &Value) -> Option<Whole> {
        if let Value::Int(n) | Value::Word(_, n) = v { Some(Whole(*n)) } else { None }
    }
    fn among(numbers: &Numbers) -> &[Whole] {
        &numbers.ints
    }
}

impl Number for Date {
    fn of(v: &Value) -> Option<Date> {
        if let Value::Date(d) = v { Some(*d) } else { None }
    }
    fn among(numbers: &Numbers) -> &[Date] {
        &numbers.dates
    }
}

impl Number for Nanos {
    fn of(v: &Value) -> Option<Nanos> {
        if let Value::Time(n) = v { Some(Nanos(*n)) } else { None }
    }
    fn among(numbers: &Numbers) -> &[Nanos] {
        &numbers.times
    }
}

impl Number for Ratio {
    fn of(v: &Value) -> Option<Ratio> {
        match v {
            Value::Dec(x) => Some(x.value),
            Value::Qty(x, _) => Ratio::of(x),
            _ => None,
        }
    }
    fn among(numbers: &Numbers) -> &[Ratio] {
        &numbers.amounts
    }
}

/// Nothing is near what is not finite.
impl Number for F64 {
    fn of(v: &Value) -> Option<F64> {
        match v {
            Value::Float(x) => Some(*x).filter(|x| x.get().is_finite()),
            Value::Qty(x, _) => F64::of(x),
            _ => None,
        }
    }
    fn among(numbers: &Numbers) -> &[F64] {
        &numbers.floats
    }
}

/// A number with a neighbour on each side.
pub(crate) trait Steps: Number {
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
