//! Every unit symbol of the language, in one place. A library adds none.
//!
//! | Written | Table | Is |
//! |---|---|---|
//! | `%` | | a hundredth, without a unit |
//! | `B KiB MiB GiB` | [`BYTES`] | a power of two, without a unit |
//! | `ns us ms s min h d` | [`TIMES`] | on a literal a `Time`; between brackets the unit second |
//! | `m kg Hz kW` | [`UNITS`], [`PREFIXES`] | SI |
//! | `°C` | | kelvin from another zero, so never part of a product |
//! | `USD` | [`Currency`] | a unit nothing converts to |
//! | `u8` | [`Word`] | a width |
//!
//! Left out, because a wrong sum would type-check: `Bq` (it is `1/s`, as `Hz`), `Gy` and `Sv` (one dimension, two
//! meanings), `lm` and `lx` (the steradian is no base unit). Left out, because no fraction is exact: the degree of an
//! angle, `pi / 180`.

use super::{ArithError, Base, Currency, Dim, DimAtom, NumError, Ratio, Suffix, Word};
use spec_lang_syntax::ast::{BinOp, Expr, ExprKind, UnOp};

/// A unit on a literal: `value * factor + offset`, in base units.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct UnitLit {
    pub dim: Dim,
    /// Above 0.
    pub factor: Ratio,
    /// `°C`: added after scaling, 273.15.
    pub offset: Option<Ratio>,
}

impl UnitLit {
    /// The factor is whole, so an `Int` stays an `Int`.
    pub fn whole(&self) -> bool {
        self.factor.den() == 1 && self.offset.is_none()
    }

    fn times(&self, other: &UnitLit) -> Result<UnitLit, ArithError> {
        Ok(UnitLit { dim: self.dim.mul(&other.dim)?, factor: self.factor.mul(other.factor)?, offset: None })
    }

    fn pow(&self, n: i32) -> Result<UnitLit, ArithError> {
        let size = self.factor.pow(n.unsigned_abs().into())?;
        let factor = if n < 0 { Ratio::ONE.div(size)? } else { size };
        Ok(UnitLit { dim: self.dim.pow(n)?, factor, offset: None })
    }
}

/// The power of two in one.
const BYTES: [(&str, u32); 4] = [("B", 0), ("KiB", 10), ("MiB", 20), ("GiB", 30)];

const SECOND: i128 = 1_000_000_000;

/// Nanoseconds in one.
const TIMES: [(&str, i128); 7] = [
    ("ns", 1),
    ("us", 1_000),
    ("ms", 1_000_000),
    ("s", SECOND),
    ("min", 60 * SECOND),
    ("h", 3_600 * SECOND),
    ("d", 86_400 * SECOND),
];

/// `90s`, `10min`, `0s`: a number of the largest unit of which it is a whole one.
pub fn time_text(nanos: i128) -> String {
    let unit = TIMES.iter().rev().find(|(_, unit)| nanos != 0 && nanos % unit == 0);
    let (symbol, unit) = unit.unwrap_or(&("s", SECOND));
    format!("{}{symbol}", nanos / unit)
}

struct Unit {
    symbol: &'static str,
    /// One of it is 10 to this power base units.
    tens: i32,
    /// Whether it takes [`PREFIXES`].
    prefixed: bool,
    powers: &'static [(Base, i32)],
}

const fn unit(symbol: &'static str, powers: &'static [(Base, i32)]) -> Unit {
    Unit { symbol, tens: 0, prefixed: true, powers }
}

/// The power of ten of each.
const PREFIXES: [(&str, i32); 8] =
    [("p", -12), ("n", -9), ("u", -6), ("m", -3), ("k", 3), ("M", 6), ("G", 9), ("T", 12)];

const UNITS: [Unit; 21] = [
    unit("m", &[(Base::M, 1)]),
    Unit { symbol: "cm", tens: -2, prefixed: false, powers: &[(Base::M, 1)] },
    Unit { symbol: "g", tens: -3, prefixed: true, powers: &[(Base::Kg, 1)] },
    unit("A", &[(Base::A, 1)]),
    unit("K", &[(Base::K, 1)]),
    unit("mol", &[(Base::Mol, 1)]),
    unit("cd", &[(Base::Cd, 1)]),
    unit("rad", &[(Base::Rad, 1)]),
    unit("Hz", &[(Base::S, -1)]),
    unit("N", &[(Base::Kg, 1), (Base::M, 1), (Base::S, -2)]),
    unit("Pa", &[(Base::Kg, 1), (Base::M, -1), (Base::S, -2)]),
    unit("J", &[(Base::Kg, 1), (Base::M, 2), (Base::S, -2)]),
    unit("W", &[(Base::Kg, 1), (Base::M, 2), (Base::S, -3)]),
    unit("C", &[(Base::A, 1), (Base::S, 1)]),
    unit("V", &[(Base::Kg, 1), (Base::M, 2), (Base::S, -3), (Base::A, -1)]),
    unit("F", &[(Base::Kg, -1), (Base::M, -2), (Base::S, 4), (Base::A, 2)]),
    unit("ohm", &[(Base::Kg, 1), (Base::M, 2), (Base::S, -3), (Base::A, -2)]),
    unit("S", &[(Base::Kg, -1), (Base::M, -2), (Base::S, 3), (Base::A, 2)]),
    unit("Wb", &[(Base::Kg, 1), (Base::M, 2), (Base::S, -2), (Base::A, -1)]),
    unit("T", &[(Base::Kg, 1), (Base::S, -2), (Base::A, -1)]),
    unit("H", &[(Base::Kg, 1), (Base::M, 2), (Base::S, -2), (Base::A, -2)]),
];

/// Every SI symbol, prefixed ones too, with its row and its power of ten.
fn si() -> impl Iterator<Item = (String, &'static Unit, i32)> {
    UNITS.iter().flat_map(|unit| {
        let prefixes = if unit.prefixed { &PREFIXES[..] } else { &[] };
        let prefixed = prefixes.iter().map(move |(p, tens)| (format!("{p}{}", unit.symbol), unit, unit.tens + tens));
        std::iter::once((unit.symbol.to_string(), unit, unit.tens)).chain(prefixed)
    })
}

/// Every symbol that may stand between brackets.
fn unit_symbols() -> impl Iterator<Item = String> {
    let times = TIMES.iter().map(|(symbol, _)| symbol.to_string());
    let currencies = Currency::all().map(|c| c.code().to_string());
    si().map(|(symbol, ..)| symbol).chain(times).chain(currencies)
}

/// Every suffix but `%`.
pub(super) fn suffixes() -> impl Iterator<Item = String> {
    let bytes = BYTES.iter().map(|(symbol, _)| symbol.to_string());
    let words = Word::ALL.into_iter().map(|w| w.name().to_string());
    unit_symbols().chain(bytes).chain(words).chain(["°C".to_string()])
}

/// The two micro signs of Unicode are a `u`.
fn ascii(symbol: &str) -> String {
    symbol.replace(['µ', 'μ'], "u")
}

fn find<T: Copy>(table: &[(&str, T)], symbol: &str) -> Option<T> {
    table.iter().find(|(name, _)| *name == symbol).map(|(_, value)| *value)
}

/// What stands behind the digits of a literal.
pub(super) fn suffix(symbol: &str) -> Result<Suffix, NumError> {
    let symbol = ascii(symbol);
    Ok(match symbol.as_str() {
        "" => Suffix::None,
        "%" => Suffix::Percent,
        "°C" => Suffix::Unit(UnitLit { offset: Some(Ratio::new(27_315, 100)?), ..plain(DimAtom::Base(Base::K))? }),
        symbol => {
            if let Some(power) = find(&BYTES, symbol) {
                Suffix::Bytes(power)
            } else if let Some(nanos) = find(&TIMES, symbol) {
                Suffix::Time(nanos)
            } else if let Some(word) = Word::named(symbol) {
                Suffix::Word(word)
            } else if let Some(currency) = Currency::named(symbol) {
                Suffix::Money(currency)
            } else if let Some(unit) = si_unit(symbol)? {
                Suffix::Unit(unit)
            } else {
                return Err(unknown(symbol, suffixes()));
            }
        }
    })
}

/// One of `atom`.
fn plain(atom: DimAtom) -> Result<UnitLit, ArithError> {
    Ok(UnitLit { dim: Dim::product([(atom, 1)])?, factor: Ratio::ONE, offset: None })
}

fn si_unit(symbol: &str) -> Result<Option<UnitLit>, ArithError> {
    let Some((_, unit, tens)) = si().find(|(name, ..)| name == symbol) else { return Ok(None) };
    let dim = Dim::product(unit.powers.iter().map(|(base, power)| (DimAtom::Base(*base), *power)))?;
    Ok(Some(UnitLit { dim, factor: Ratio::decimal(1, -tens, Ratio::ONE)?, offset: None }))
}

/// A unit between brackets: `m/s²`, `1/rad`, `USD/EUR`, `kg*m^2`. `param` says which names are generic parameters
/// that stand for a unit; they win over symbols, as every declared name wins over a core one.
///
/// `B` and `KiB` are refused: a byte size carries no unit.
pub fn unit_expr(e: &Expr, param: &dyn Fn(&str) -> Option<DimAtom>) -> Result<UnitLit, NumError> {
    let unit = |e| unit_expr(e, param);
    match &e.kind {
        ExprKind::Name(name) => named_unit(name, param),
        ExprKind::Group { args, trailing_comma: false } => match args.as_slice() {
            [arg] if arg.name.is_none() => unit(&arg.value),
            _ => Err(NumError::Malformed),
        },
        ExprKind::Sup(base, n) => Ok(unit(base)?.pow(i32::from(*n))?),
        ExprKind::Binary(BinOp::Pow, base, n) => Ok(unit(base)?.pow(exponent(n)?)?),
        ExprKind::Binary(BinOp::Mul, a, b) => Ok(unit(a)?.times(&unit(b)?)?),
        ExprKind::Binary(BinOp::Div, a, b) => {
            let under = unit(b)?.pow(-1)?;
            match &a.kind {
                ExprKind::Num(one) if one == "1" => Ok(under),
                _ => Ok(unit(a)?.times(&under)?),
            }
        }
        _ => Err(NumError::Malformed),
    }
}

fn named_unit(name: &str, param: &dyn Fn(&str) -> Option<DimAtom>) -> Result<UnitLit, NumError> {
    if let Some(atom) = param(name) {
        return Ok(plain(atom)?);
    }
    let symbol = ascii(name);
    if let Some(nanos) = find(&TIMES, &symbol) {
        Ok(UnitLit { factor: Ratio::new(nanos, SECOND)?, ..plain(DimAtom::Base(Base::S))? })
    } else if let Some(currency) = Currency::named(&symbol) {
        Ok(plain(DimAtom::Cur(currency))?)
    } else {
        si_unit(&symbol)?.ok_or_else(|| unknown(&symbol, unit_symbols()))
    }
}

/// `2` or `-2`.
fn exponent(e: &Expr) -> Result<i32, NumError> {
    match &e.kind {
        ExprKind::Num(n) if n.bytes().all(|b| b.is_ascii_digit()) => n.parse().map_err(|_| NumError::TooLarge),
        ExprKind::Unary(UnOp::Neg, n) if matches!(n.kind, ExprKind::Num(_)) => Ok(-exponent(n)?),
        _ => Err(NumError::Malformed),
    }
}

/// The nearest symbol is the only one that differs in case alone, or else the only unit a single edit away. Between
/// two there is no guess: `KB` is as near to `KiB` as to `B`.
fn unknown(symbol: &str, known: impl Iterator<Item = String>) -> NumError {
    let known: Vec<String> = known.collect();
    let only = |near: &dyn Fn(&str) -> bool| {
        let mut found = known.iter().filter(|k| near(k));
        found.next().filter(|_| found.next().is_none()).cloned()
    };
    let other_case = only(&|k| k.eq_ignore_ascii_case(symbol));
    let one_edit = only(&|k| one_edit(k, symbol) && Currency::named(k).is_none());
    let nearest = match other_case {
        // `kgs` is as near to the currency `KGS` as to `kg`.
        Some(currency) if one_edit.is_some() && Currency::named(&currency).is_some() => None,
        other_case => other_case.or(one_edit),
    };
    NumError::UnknownSuffix { suffix: symbol.to_string(), nearest }
}

/// Whether one character more, less or other makes `a` of `b`.
fn one_edit(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a[head..].iter().rev().zip(b[head..].iter().rev()).take_while(|(x, y)| x == y).count();
    a.len().max(b.len()) - head - tail == 1
}
