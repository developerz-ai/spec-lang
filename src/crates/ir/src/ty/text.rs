//! A type as source writes it.

use super::{Brand, Level, RangeTy, Scale, Size, SizeOp, Ty, TyArg};
use crate::ids::DeclRef;
use crate::num::{Dim, DimAtom, Ratio, Rounding, time_text};
use crate::program::Program;
use std::collections::BTreeMap;

/// Writes types; the reader chooses how a declaration is called and how a claim is quoted.
pub struct TyText<'a> {
    pub p: &'a Program,
    pub name: &'a dyn Fn(DeclRef) -> String,
    /// The source of a claim, from its text.
    pub claim: &'a dyn Fn(&str) -> String,
}

impl std::fmt::Debug for TyText<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TyText").finish_non_exhaustive()
    }
}

impl TyText<'_> {
    /// `Set[Tag]`, `Text where ...`.
    pub fn ty(&self, t: &Ty) -> String {
        let of = |word: &str, inner: &Ty| format!("{word}[{}]", self.ty(inner));
        match t {
            Ty::Unit => "()".into(),
            Ty::Bool => "Bool".into(),
            Ty::Int => "Int".into(),
            Ty::Text => "Text".into(),
            Ty::Bytes => "Bytes".into(),
            Ty::Time => "Time".into(),
            Ty::Regex => "Regex".into(),
            Ty::Url => "Url".into(),
            Ty::Date => "Date".into(),
            Ty::Token => "Token".into(),
            Ty::Data => "Data".into(),
            Ty::Float => "Float".into(),
            Ty::Word(w) => w.name().into(),
            Ty::Decimal(Scale::Digits(n)) => format!("Decimal[{n}]"),
            Ty::Decimal(Scale::Currency | Scale::Exact) => "Decimal".into(),
            Ty::Qty(base, unit) => match &**base {
                Ty::Decimal(Scale::Currency) => format!("Money[{}]", dim_text(unit)),
                base => format!("{}[{}]", self.ty(base), dim_text(unit)),
            },
            Ty::Param(i) => param(*i),
            Ty::Named(id, args) => {
                let name = (self.name)(DeclRef::Type(*id));
                if args.is_empty() { name } else { format!("{name}[{}]", self.args(args)) }
            }
            Ty::Id(Brand::Type(id)) => format!("Id[{}]", (self.name)(DeclRef::Type(*id))),
            Ty::Id(Brand::Name(name)) => format!("Id[{name}]"),
            Ty::Id(Brand::Param(i)) => format!("Id[{}]", param(*i)),
            Ty::Option(x) => of("Option", x),
            Ty::List(x) => of("List", x),
            Ty::Set(x) => of("Set", x),
            Ty::Map(k, v) => format!("Map[{}, {}]", self.ty(k), self.ty(v)),
            // `(T)` would read back as `T`, so a tuple of one keeps its comma.
            Ty::Tuple(ts) => format!("({}{}", self.tys(ts), if ts.len() == 1 { ",)" } else { ")" }),
            Ty::Range(r) => range(r),
            Ty::RangeOf(x) => of("Range", x),
            Ty::Len(x, lo, hi) if lo == hi => format!("{}[{}]", self.ty(x), size(lo)),
            Ty::Len(x, lo, hi) => format!("{}[{}..={}]", self.ty(x), size(lo), size(hi)),
            Ty::Where(x, claim) => {
                format!("{} where {}", self.ty(x), (self.claim)(self.p.snippet(self.p.claim(claim.id).expr.span)))
            }
            Ty::Func(params, result) => match params.as_slice() {
                [one @ Ty::Func(..)] => format!("({}) -> {}", self.ty(one), self.ty(result)),
                [one] => format!("{} -> {}", self.ty(one), self.ty(result)),
                _ => format!("({}) -> {}", self.tys(params), self.ty(result)),
            },
            Ty::Trace(set) => {
                let rules = set.rules.iter().map(|r| DeclRef::Rule(*r));
                let all: Vec<_> = rules.chain(set.writers.iter().map(|s| DeclRef::State(*s))).collect();
                let names: Vec<_> = all.iter().map(|d| (self.name)(*d)).collect();
                let mut uses: BTreeMap<&str, usize> = BTreeMap::new();
                names.iter().for_each(|name| *uses.entry(name).or_default() += 1);
                // Two modules may call a rule alike, as an app does with those that it calls.
                let one = |(d, name): (&DeclRef, &String)| match uses.get(name.as_str()) {
                    Some(1) => name.clone(),
                    _ => self.p.qualified(self.p.info(*d)),
                };
                format!("Trace[{}]", all.iter().zip(&names).map(one).collect::<Vec<_>>().join(" | "))
            }
            Ty::Replicated(x, level) => {
                let level = match level {
                    Level::Eventual => "eventual",
                    Level::Causal => "causal",
                    Level::Linear => "linear",
                };
                format!("Replicated[{}, {level}]", self.ty(x))
            }
            Ty::Atomic(x) => of("Atomic", x),
            Ty::Array(x, n) => format!("Array[{}, {}]", self.ty(x), size(n)),
        }
    }

    fn tys(&self, ts: &[Ty]) -> String {
        ts.iter().map(|t| self.ty(t)).collect::<Vec<_>>().join(", ")
    }

    fn args(&self, args: &[TyArg]) -> String {
        let one = |a: &TyArg| match a {
            TyArg::Ty(t) => self.ty(t),
            TyArg::Dim(d) => dim_text(d),
            TyArg::Size(s) => size(s),
        };
        args.iter().map(one).collect::<Vec<_>>().join(", ")
    }
}

/// A parameter of a generic declaration, by its place: a type alone does not say what its declaration calls it.
fn param(i: u32) -> String {
    format!("_{i}")
}

/// The bounds as literals of the type they bound.
fn range(r: &RangeTy) -> String {
    let float = |x: Ratio| if x.den() == 1 { format!("{}.0", x.num()) } else { x.text(None) };
    let bound = |x: Ratio| match &r.base {
        Ty::Time if x.den() == 1 => time_text(x.num()),
        Ty::Float => float(x),
        Ty::Qty(base, unit) => match (&**base, unit.currency()) {
            (Ty::Decimal(scale), Some(currency)) => format!("{}{}", x.text(scale.digits(unit)), currency.code()),
            (Ty::Float, _) => format!("{}[{}]", float(x), dim_text(unit)),
            _ => format!("{}[{}]", x.text(None), dim_text(unit)),
        },
        _ => x.text(None),
    };
    format!("{}{}{}", bound(r.lo), if r.inclusive { "..=" } else { "..<" }, bound(r.hi))
}

fn size(s: &Size) -> String {
    let infix = |op: &str, a: &Size, b: &Size| format!("({} {op} {})", size(a), size(b));
    match s {
        Size::Is(n) => n.to_string(),
        Size::Param(i) => param(*i),
        Size::Op(SizeOp::Add, a, b) => infix("+", a, b),
        Size::Op(SizeOp::Sub, a, b) => infix("-", a, b),
        Size::Op(SizeOp::Mul, a, b) => infix("*", a, b),
        Size::Op(SizeOp::Mod, a, b) => infix("mod", a, b),
        Size::Op(SizeOp::Pow, a, b) => infix("^", a, b),
        Size::Op(SizeOp::Shl, a, b) => infix("shl", a, b),
        Size::Op(SizeOp::Min, a, b) => format!("{}.min({})", size(a), size(b)),
        Size::Op(SizeOp::Max, a, b) => format!("{}.max({})", size(a), size(b)),
        Size::Op(SizeOp::Div(mode), a, b) => {
            let mode = match mode {
                Rounding::Floor => "floor",
                Rounding::Ceil => "ceil",
                Rounding::Trunc => "trunc",
                Rounding::Away => "away",
                Rounding::HalfEven => "half_even",
                Rounding::HalfAway => "half_away",
            };
            format!("{}.div({}, {mode})", size(a), size(b))
        }
    }
}

/// A unit as source writes it: `m*kg/s^2`.
pub fn dim_text(d: &Dim) -> String {
    let atom = |a: DimAtom| match a {
        DimAtom::Base(b) => b.symbol().to_string(),
        DimAtom::Cur(c) => c.code().to_string(),
        DimAtom::Param(i) | DimAtom::Var(i) => param(i),
    };
    let power = |a: DimAtom, n: u32| if n == 1 { atom(a) } else { format!("{}^{n}", atom(a)) };
    let over: Vec<String> = d.powers().filter(|(_, n)| *n > 0).map(|(a, n)| power(a, n.unsigned_abs())).collect();
    let under = d.powers().filter(|(_, n)| *n < 0).map(|(a, n)| format!("/{}", power(a, n.unsigned_abs())));
    let over = if over.is_empty() { "1".to_string() } else { over.join("*") };
    under.fold(over, |text, part| text + &part)
}

#[cfg(test)]
mod tests {
    use super::super::ClaimUse;
    use super::*;
    use crate::ids::{ClaimId, TypeId};
    use crate::num::{Base, Currency, Word};

    #[test]
    fn a_type_reads_as_it_is_written() {
        let src = "type Tag = Text where self.size > 0;";
        let p = crate::load_sources(vec![("m".into(), "m.slg".into(), src.into())]).unwrap();
        let one = |t: Ty| Box::new(t);
        let lone = |t: Ty| Ty::Tuple(vec![t]);
        let step = || Ty::Func(vec![Ty::Int], one(Ty::Int));
        let speed = Dim::product([(DimAtom::Base(Base::M), 1), (DimAtom::Base(Base::S), -2)]).unwrap();
        let usd = Dim::product([(DimAtom::Cur(Currency::named("USD").unwrap()), 1)]).unwrap();
        let tag = TypeId(p.types.iter().position(|t| t.info.name == "Tag").unwrap() as u32);
        let cases = [
            ("(Int,)", lone(Ty::Int)),
            ("List[(Int,)]", Ty::List(one(lone(Ty::Int)))),
            ("(Int,) -> (Text,)", Ty::Func(vec![lone(Ty::Int)], one(lone(Ty::Text)))),
            ("(Int -> Int) -> Int -> Int", Ty::Func(vec![step()], one(step()))),
            ("((Int,), Text) -> Bool", Ty::Func(vec![lone(Ty::Int), Ty::Text], one(Ty::Bool))),
            ("Float[m/s^2]", Ty::Qty(one(Ty::Float), speed)),
            ("Money[USD]", Ty::Qty(one(Ty::Decimal(Scale::Currency)), usd)),
            ("Decimal[2]", Ty::Decimal(Scale::Digits(2))),
            ("0..<10", Ty::int_range(0, 10, false)),
            ("Text[1..=500]", Ty::Len(one(Ty::Text), Size::Is(1), Size::Is(500))),
            ("Bytes[16]", Ty::Len(one(Ty::Bytes), Size::Is(16), Size::Is(16))),
            ("Array[u8, 4]", Ty::Array(one(Ty::Word(Word::U8)), Size::Is(4))),
            ("(Int, Text) -> Bool", Ty::Func(vec![Ty::Int, Ty::Text], one(Ty::Bool))),
            ("Tag[Id[User]]", Ty::Named(tag, vec![TyArg::Ty(Ty::Id(Brand::Name("User".into())))])),
            ("Text where self.size > 0", Ty::Where(one(Ty::Text), ClaimUse { id: ClaimId(0), args: Vec::new() })),
        ];
        let text = TyText { p: &p, name: &|d| p.info(d).name.clone(), claim: &str::to_string };
        for (want, ty) in cases {
            assert_eq!(text.ty(&ty), want);
        }
    }
}
