//! Units as the free abelian group over base units and currencies (`docs/idea/30-type-rules.md`, section 5).

use super::{ArithError, Currency};
use std::collections::BTreeMap;

/// A product of base units and currencies with exponents: `m/s^2` is `{M: 1, S: -2}`, no unit is the empty one.
/// No exponent is 0, so `==` is equality of units.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Dim(BTreeMap<DimAtom, i32>);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DimAtom {
    Base(Base),
    Cur(Currency),
    /// A generic parameter bound to a unit or a currency.
    Param(u32),
    /// Only while typing.
    Var(u32),
}

/// The base units: SI's seven, and the radian, which SI counts as 1: `rad/s` is not `Hz`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Base {
    M,
    Kg,
    S,
    A,
    K,
    Mol,
    Cd,
    Rad,
}

impl Base {
    pub const ALL: [Base; 8] = [Base::M, Base::Kg, Base::S, Base::A, Base::K, Base::Mol, Base::Cd, Base::Rad];

    pub fn symbol(self) -> &'static str {
        match self {
            Base::M => "m",
            Base::Kg => "kg",
            Base::S => "s",
            Base::A => "A",
            Base::K => "K",
            Base::Mol => "mol",
            Base::Cd => "cd",
            Base::Rad => "rad",
        }
    }
}

impl DimAtom {
    /// As source writes it; `None` of a parameter.
    pub fn symbol(self) -> Option<&'static str> {
        match self {
            DimAtom::Base(base) => Some(base.symbol()),
            DimAtom::Cur(currency) => Some(currency.code()),
            DimAtom::Param(_) | DimAtom::Var(_) => None,
        }
    }

    pub fn named(symbol: &str) -> Option<DimAtom> {
        let base = Base::ALL.into_iter().find(|base| base.symbol() == symbol).map(DimAtom::Base);
        base.or_else(|| Currency::named(symbol).map(DimAtom::Cur))
    }
}

impl From<DimAtom> for Dim {
    fn from(atom: DimAtom) -> Dim {
        Dim(BTreeMap::from([(atom, 1)]))
    }
}

impl From<Currency> for Dim {
    fn from(currency: Currency) -> Dim {
        DimAtom::Cur(currency).into()
    }
}

impl Dim {
    /// That of a plain number.
    pub const NONE: Dim = Dim(BTreeMap::new());

    /// The product of these powers. An atom may come more than once.
    pub fn product(powers: impl IntoIterator<Item = (DimAtom, i32)>) -> Result<Dim, ArithError> {
        let mut sums: BTreeMap<DimAtom, i64> = BTreeMap::new();
        for (atom, power) in powers {
            *sums.entry(atom).or_default() += i64::from(power);
        }
        sums.retain(|_, sum| *sum != 0);
        let narrow = |(atom, sum)| Ok((atom, i32::try_from(sum).map_err(|_| ArithError::TooLarge)?));
        Ok(Dim(sums.into_iter().map(narrow).collect::<Result<_, ArithError>>()?))
    }

    /// No unit: a plain number.
    pub fn is_none(&self) -> bool {
        self.0.is_empty()
    }

    /// The one currency it is.
    pub fn currency(&self) -> Option<Currency> {
        let mut powers = self.powers();
        match (powers.next(), powers.next()) {
            (Some((DimAtom::Cur(c), 1)), None) => Some(c),
            _ => None,
        }
    }

    /// The exponent of `atom`, 0 when it is not there.
    pub fn power(&self, atom: DimAtom) -> i32 {
        self.0.get(&atom).copied().unwrap_or(0)
    }

    /// Every atom with its exponent, never 0, in the order of atoms.
    pub fn powers(&self) -> impl Iterator<Item = (DimAtom, i32)> + '_ {
        self.0.iter().map(|(atom, power)| (*atom, *power))
    }

    pub fn mul(&self, other: &Dim) -> Result<Dim, ArithError> {
        Dim::product(self.powers().chain(other.powers()))
    }

    pub fn div(&self, other: &Dim) -> Result<Dim, ArithError> {
        self.mul(&other.pow(-1)?)
    }

    pub fn pow(&self, n: i32) -> Result<Dim, ArithError> {
        let power = |(atom, power): (DimAtom, i32)| Some((atom, power.checked_mul(n)?));
        let powers: Option<Vec<_>> = self.powers().map(power).collect();
        Dim::product(powers.ok_or(ArithError::TooLarge)?)
    }
}
