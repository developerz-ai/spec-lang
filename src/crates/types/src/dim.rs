//! What a number with digits or a unit is after an operation (`docs/idea/30-type-rules.md`, units).

use crate::ty::Type;
use spec_lang_ir::Scale;
use spec_lang_ir::num::{Base, Dim, DimAtom};

/// The scale of `a + b`: that of the one with more digits, and exact when either is.
pub(crate) fn wider(a: Scale, b: Scale, unit: &Dim) -> Scale {
    match (a.digits(unit), b.digits(unit)) {
        (Some(x), Some(y)) if x >= y => a,
        (Some(_), Some(_)) => b,
        _ => Scale::Exact,
    }
}

/// A `Time` beside a `Float` counts in seconds.
fn second() -> Dim {
    Dim::from(DimAtom::Base(Base::S))
}

/// What `a + b` and `a - b` are, of the same kind and unit.
pub(crate) fn sum(a: &Type, b: &Type) -> Option<Type> {
    match (a, b) {
        (Type::Decimal(s, u), Type::Decimal(t, v)) if u == v => Some(Type::Decimal(wider(*s, *t, u), u.clone())),
        _ => (a == b).then(|| a.clone()),
    }
}

/// What `a ^ n` is. A unit takes part in it, so `n` has to be known then.
pub(crate) fn power(a: &Type, n: Option<i128>) -> Option<Type> {
    Some(match a {
        Type::Int(u) if u.is_none() => a.clone(),
        Type::Word(_) => a.clone(),
        Type::Decimal(_, u) if u.is_none() => Type::Decimal(Scale::Exact, Dim::NONE),
        Type::Float(u) if u.is_none() => a.clone(),
        Type::Float(u) => Type::Float(u.pow(i32::try_from(n?).ok()?).ok()?),
        _ => return None,
    })
}

/// The unit of the square root of a number of `unit`; `None` where a part of it is no square.
pub(crate) fn root(unit: &Dim) -> Option<Dim> {
    let half = |(atom, power): (DimAtom, i32)| (power % 2 == 0).then_some((atom, power / 2));
    Dim::product(unit.powers().map(half).collect::<Option<Vec<_>>>()?).ok()
}

/// What `a * b` is; `None` where the two do not multiply.
pub(crate) fn product(a: &Type, b: &Type) -> Option<Type> {
    Some(match (a, b) {
        (Type::Int(u), Type::Int(v)) => Type::Int(u.mul(v).ok()?),
        (Type::Int(u), Type::Time) | (Type::Time, Type::Int(u)) if u.is_none() => Type::Time,
        (Type::Word(w), Type::Word(v)) if w == v => Type::Word(*w),
        (Type::Float(u), Type::Float(v)) => Type::Float(u.mul(v).ok()?),
        (Type::Float(u), Type::Time) | (Type::Time, Type::Float(u)) => Type::Float(u.mul(&second()).ok()?),
        (Type::Decimal(s, u), Type::Int(v)) | (Type::Int(v), Type::Decimal(s, u)) if v.is_none() => {
            Type::Decimal(*s, u.clone())
        }
        (Type::Decimal(_, u), Type::Decimal(_, v)) if u.is_none() || v.is_none() => {
            Type::Decimal(Scale::Exact, u.mul(v).ok()?)
        }
        // A rate: `Money[EUR] * Float[USD/EUR]`.
        (Type::Decimal(_, u), Type::Float(rate)) | (Type::Float(rate), Type::Decimal(_, u)) if !rate.is_none() => {
            let to = u.mul(rate).ok()?;
            u.currency().and(to.currency())?;
            Type::Decimal(Scale::Exact, to)
        }
        _ => return None,
    })
}

/// What `a / b` is; `None` where the two do not divide. Of whole numbers the author says how to round, so theirs is no
/// answer of `/`.
pub(crate) fn quotient(a: &Type, b: &Type) -> Option<Type> {
    Some(match (a, b) {
        (Type::Time, Type::Time) => Type::Float(Dim::NONE),
        (Type::Float(u), Type::Float(v)) => Type::Float(u.div(v).ok()?),
        (Type::Float(u), Type::Time) => Type::Float(u.div(&second()).ok()?),
        (Type::Decimal(_, u), Type::Int(v)) if v.is_none() => Type::Decimal(Scale::Exact, u.clone()),
        (Type::Decimal(_, u), Type::Decimal(_, v)) if v.is_none() || u == v => {
            Type::Decimal(Scale::Exact, u.div(v).ok()?)
        }
        _ => return None,
    })
}
