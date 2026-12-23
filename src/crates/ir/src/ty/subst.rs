//! A generic type with its arguments in place of its parameters. Everything downstream works on types without
//! parameters, so this is the one place that knows what an argument does.

use super::{Brand, ClaimUse, RangeTy, Size, Ty, TyArg};
use crate::num::{Dim, DimAtom};
use std::borrow::Cow;

impl Ty {
    /// The type with `args[i]` for its parameter `i`. A parameter without an argument of its kind stays, and so does
    /// a unit whose exponent or a size whose value is out of range: such a type is still generic.
    pub fn subst(&self, args: &[TyArg]) -> Cow<'_, Ty> {
        if args.is_empty() { Cow::Borrowed(self) } else { Cow::Owned(replace(self, args)) }
    }
}

impl TyArg {
    /// [`Ty::subst`] of what the argument is made of.
    pub fn subst(&self, args: &[TyArg]) -> TyArg {
        arg(self, args)
    }
}

fn boxed(t: &Ty, args: &[TyArg]) -> Box<Ty> {
    Box::new(replace(t, args))
}

fn all(ts: &[Ty], args: &[TyArg]) -> Vec<Ty> {
    ts.iter().map(|t| replace(t, args)).collect()
}

fn replace(t: &Ty, args: &[TyArg]) -> Ty {
    match t {
        Ty::Unit
        | Ty::Bool
        | Ty::Int
        | Ty::Text
        | Ty::Bytes
        | Ty::Time
        | Ty::Regex
        | Ty::Url
        | Ty::Date
        | Ty::Token
        | Ty::Data
        | Ty::Float
        | Ty::Word(_)
        | Ty::Decimal(_)
        | Ty::Trace(_) => t.clone(),
        Ty::Param(i) => match args.get(*i as usize) {
            Some(TyArg::Ty(t)) => t.clone(),
            _ => t.clone(),
        },
        Ty::Qty(base, unit) => Ty::qty(replace(base, args), dim(unit, args)),
        Ty::Named(id, own) => Ty::Named(*id, own.iter().map(|a| arg(a, args)).collect()),
        Ty::Id(of) => Ty::Id(brand(of, args)),
        Ty::Option(x) => Ty::Option(boxed(x, args)),
        Ty::List(x) => Ty::List(boxed(x, args)),
        Ty::Set(x) => Ty::Set(boxed(x, args)),
        Ty::Map(k, v) => Ty::Map(boxed(k, args), boxed(v, args)),
        Ty::Tuple(ts) => Ty::Tuple(all(ts, args)),
        Ty::Range(r) => Ty::Range(Box::new(RangeTy { base: replace(&r.base, args), ..**r })),
        Ty::RangeOf(x) => Ty::RangeOf(boxed(x, args)),
        Ty::Len(x, lo, hi) => Ty::Len(boxed(x, args), size(lo, args), size(hi, args)),
        Ty::Where(x, claim) => {
            let own = claim.args.iter().map(|a| arg(a, args)).collect();
            Ty::Where(boxed(x, args), ClaimUse { id: claim.id, args: own })
        }
        Ty::Func(params, result) => Ty::Func(all(params, args), boxed(result, args)),
        Ty::Replicated(x, level) => Ty::Replicated(boxed(x, args), *level),
        Ty::Atomic(x) => Ty::Atomic(boxed(x, args)),
        Ty::Array(x, n) => Ty::Array(boxed(x, args), size(n, args)),
    }
}

fn arg(a: &TyArg, args: &[TyArg]) -> TyArg {
    match a {
        TyArg::Ty(t) => TyArg::Ty(replace(t, args)),
        TyArg::Dim(d) => TyArg::Dim(dim(d, args)),
        TyArg::Size(s) => TyArg::Size(size(s, args)),
    }
}

fn size(s: &Size, args: &[TyArg]) -> Size {
    match s {
        Size::Is(_) => s.clone(),
        Size::Param(i) => match args.get(*i as usize) {
            Some(TyArg::Size(n)) => n.clone(),
            _ => s.clone(),
        },
        Size::Op(op, a, b) => Size::op(*op, size(a, args), size(b, args)),
    }
}

fn brand(b: &Brand, args: &[TyArg]) -> Brand {
    match b {
        Brand::Type(_) | Brand::Name(_) => b.clone(),
        Brand::Param(i) => match args.get(*i as usize) {
            Some(TyArg::Ty(Ty::Named(t, _))) => Brand::Type(*t),
            _ => b.clone(),
        },
    }
}

fn dim(d: &Dim, args: &[TyArg]) -> Dim {
    let mut out = Dim::default();
    for (atom, power) in d.powers() {
        let part = match atom {
            DimAtom::Param(i) => match args.get(i as usize) {
                Some(TyArg::Dim(unit)) => unit.pow(power),
                _ => Dim::product([(atom, power)]),
            },
            DimAtom::Base(_) | DimAtom::Cur(_) | DimAtom::Var(_) => Dim::product([(atom, power)]),
        };
        match part.and_then(|part| out.mul(&part)) {
            Ok(product) => out = product,
            Err(_) => return d.clone(),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::{Scale, SizeOp};
    use super::*;
    use crate::ids::{ClaimId, TypeId};
    use crate::num::{Base, Currency};

    fn unit(atom: DimAtom, power: i32) -> Dim {
        Dim::product([(atom, power)]).unwrap()
    }

    #[test]
    fn every_kind_of_parameter_takes_its_argument() {
        let user = Ty::Named(TypeId(7), Vec::new());
        let args = [TyArg::Ty(user.clone()), TyArg::Size(Size::Is(3)), TyArg::Dim(unit(DimAtom::Base(Base::M), 1))];
        let double = Size::op(SizeOp::Mul, Size::Param(1), Size::Is(2));
        let cases = [
            (Ty::Param(0), user.clone()),
            (Ty::Id(Brand::Param(0)), Ty::Id(Brand::Type(TypeId(7)))),
            (Ty::Array(Box::new(Ty::Param(0)), double), Ty::Array(Box::new(user.clone()), Size::Is(6))),
            (
                Ty::Qty(Box::new(Ty::Float), unit(DimAtom::Param(2), -2)),
                Ty::Qty(Box::new(Ty::Float), unit(DimAtom::Base(Base::M), -2)),
            ),
            // Its own arguments and those of its claim, which is the same claim.
            (
                Ty::Where(
                    Box::new(Ty::Named(TypeId(1), vec![TyArg::Ty(Ty::Param(0))])),
                    ClaimUse { id: ClaimId(4), args: vec![TyArg::Size(Size::Param(1))] },
                ),
                Ty::Where(
                    Box::new(Ty::Named(TypeId(1), vec![TyArg::Ty(user)])),
                    ClaimUse { id: ClaimId(4), args: vec![TyArg::Size(Size::Is(3))] },
                ),
            ),
        ];
        for (generic, want) in cases {
            assert_eq!(*generic.subst(&args), want);
        }
    }

    #[test]
    fn a_unit_that_cancels_leaves_a_plain_number() {
        let per_metre = Dim::product([(DimAtom::Param(0), 1), (DimAtom::Base(Base::M), -1)]).unwrap();
        let ratio = Ty::Qty(Box::new(Ty::Float), per_metre);
        assert_eq!(*ratio.subst(&[TyArg::Dim(unit(DimAtom::Base(Base::M), 1))]), Ty::Float);
        let usd = DimAtom::Cur(Currency::named("USD").unwrap());
        let money = Ty::qty(Ty::Decimal(Scale::Currency), unit(DimAtom::Param(0), 1));
        let Ty::Qty(_, of) = money.subst(&[TyArg::Dim(unit(usd, 1))]).into_owned() else { panic!("no unit") };
        assert_eq!(of.power(usd), 1);
    }

    #[test]
    fn a_type_without_arguments_is_borrowed() {
        assert!(matches!(Ty::Param(0).subst(&[]), Cow::Borrowed(Ty::Param(0))));
        assert_eq!(*Ty::Param(5).subst(&[TyArg::Ty(Ty::Int)]), Ty::Param(5));
    }
}
