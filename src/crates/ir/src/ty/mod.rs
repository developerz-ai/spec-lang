//! Declared types (`docs/idea/30-type-rules.md`).
//!
//! | Module | Holds |
//! |---|---|
//! | here | [`Ty`], what a parameter, a field, a state, a constant or a `type` body writes |
//! | `size` | [`Size`], a whole number known at build |
//! | `subst` | [`Ty::subst`], a generic type with its arguments |
//! | `text` | [`TyText`], a type as source writes it |

mod size;
mod subst;
mod text;

pub use size::{MOST_ITEMS, Size, SizeOp};
pub use text::{TyText, dim_text};

use crate::expr::Expr;
use crate::ids::{ClaimId, ModuleId, RuleId, StateId, TypeId};
use crate::num::{ArithError, Currency, Dim, DimAtom, Ratio, Word};
use spec_lang_syntax::Span;
use std::borrow::Cow;

/// A type as written, every name resolved. `Money[USD]` is `Qty(Decimal(Currency), USD)`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ty {
    /// `()`.
    Unit,
    Bool,
    /// Exact and unbounded in the language; the engine's limit is in its docs.
    Int,
    /// Unicode text; size counts code points.
    Text,
    Bytes,
    /// A length of time, or a point of it since the world began.
    Time,
    /// `re"..."`.
    Regex,
    Url,
    /// A calendar day.
    Date,
    /// A secret nobody can guess.
    Token,
    /// Any data: `body: Data` of an outside call.
    Data,
    Float,
    /// `u8 ... i64`.
    Word(Word),
    Decimal(Scale),
    /// An `Int`, a `Decimal` or a `Float` with a unit or a currency. Never an empty one: built by [`Ty::qty`] only.
    Qty(Box<Ty>, Dim),
    /// The generic parameter of the declaration at this index.
    Param(u32),
    /// A declared type: record, sum, alias or rule set ([`crate::TypeDef`]), with an argument for each of its generics.
    Named(TypeId, Vec<TyArg>),
    Id(Brand),
    Option(Box<Ty>),
    List(Box<Ty>),
    /// Iterates in ascending order.
    Set(Box<Ty>),
    /// Iterates in ascending key order.
    Map(Box<Ty>, Box<Ty>),
    Tuple(Vec<Ty>),
    /// `1..=5`, `40ms..=60ms`: the values between two constants.
    Range(Box<RangeTy>),
    /// The type of a range used as a value. Written `Range[T]`, in `libs/core` only.
    RangeOf(Box<Ty>),
    /// `Text[1..=500]`, `Bytes[16]`: a type with a size, the least and the most it may be.
    Len(Box<Ty>, Size, Size),
    /// `T where claim`: values of `T` for which the claim holds.
    Where(Box<Ty>, ClaimUse),
    /// `(A, B) -> R`.
    Func(Vec<Ty>, Box<Ty>),
    /// `Trace[r | ...]`: parameters of tests and laws only.
    Trace(TraceSet),
    /// `Replicated[T, eventual]`: on a `state` only.
    Replicated(Box<Ty>, Level),
    /// `Atomic[T]`: machine altitude.
    Atomic(Box<Ty>),
    /// `Array[T, n]`: machine altitude.
    Array(Box<Ty>, Size),
}

/// `lo..=hi` or `lo..<hi`. The bounds are the values of the literals, in the base unit of `base`: nanoseconds for a
/// `Time`. So `0..=1000` and `0..=1e3` are one type.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RangeTy {
    pub base: Ty,
    pub lo: Ratio,
    pub hi: Ratio,
    pub inclusive: bool,
}

/// An argument of a generic declaration.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TyArg {
    Ty(Ty),
    Dim(Dim),
    Size(Size),
}

/// What an id is an id of.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Brand {
    Type(TypeId),
    /// A name no type has is a brand by its spelling.
    Name(String),
    Param(u32),
}

/// The digits a `Decimal` keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Scale {
    /// `Decimal[2]`.
    Digits(u32),
    /// `Money[C]`: those of the currency in the [`Ty::Qty`] around it.
    Currency,
    /// `Decimal`: any value, an exact fraction.
    Exact,
}

impl Scale {
    /// How many digits after the point a decimal with this `unit` keeps; `None` of an exact one.
    pub fn digits(self, unit: &Dim) -> Option<u32> {
        match self {
            Scale::Digits(n) => Some(n),
            Scale::Currency => unit.currency().map(Currency::digits),
            Scale::Exact => None,
        }
    }
}

/// What reads of a replicated state may miss.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Eventual,
    Causal,
    Linear,
}

/// The rules a trace calls, in written order, each once.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct TraceSet {
    pub rules: Vec<RuleId>,
    /// `Trace[lines]`: every rule that writes this state. Lowering turns it into `rules`, so it is empty in a finished
    /// program.
    pub writers: Vec<StateId>,
}

/// A `where` claim on a type.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ClaimUse {
    pub id: ClaimId,
    /// What the generics of the declaration that writes the claim are here.
    pub args: Vec<TyArg>,
}

/// A claim: a `Bool` expression in which the local `self` is the value.
#[derive(Clone, Debug)]
pub struct Claim {
    pub expr: Expr,
    /// The module whose names the claim was resolved in.
    pub module: ModuleId,
    /// The type before the claim: what `self` is.
    pub self_ty: Ty,
}

/// A generic parameter: `[T]`, `[n: Int]`, `[C: Currency]`, `[u: Dim]`.
#[derive(Clone, Debug)]
pub struct Generic {
    pub name: String,
    pub bound: Bound,
    pub span: Span,
}

impl Generic {
    /// The argument that leaves this parameter, the `i`-th, as it is: what it stands for in its own declaration.
    pub fn itself(&self, i: u32) -> TyArg {
        match self.bound {
            Bound::Type | Bound::Number | Bound::Key => TyArg::Ty(Ty::Param(i)),
            Bound::Dim | Bound::Currency => TyArg::Dim(Dim::product([(DimAtom::Param(i), 1)]).unwrap_or_default()),
            Bound::Int => TyArg::Size(Size::Param(i)),
        }
    }
}

/// What an argument for a generic parameter must be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bound {
    Type,
    Dim,
    Currency,
    Int,
    /// `libs/core` only: a type `sum` adds.
    Number,
    /// `libs/core` only: a type with an order.
    Key,
}

impl Ty {
    /// `base` with a unit; without one it is `base`.
    pub fn qty(base: Ty, unit: Dim) -> Ty {
        if unit.is_none() { base } else { Ty::Qty(Box::new(base), unit) }
    }

    /// `lo..=hi` or `lo..<hi` over `Int`.
    pub fn int_range(lo: i128, hi: i128, inclusive: bool) -> Ty {
        Ty::Range(Box::new(RangeTy { base: Ty::Int, lo: Ratio::from(lo), hi: Ratio::from(hi), inclusive }))
    }

    /// The type without its claims: `Title` (`Text where is_title(self)`) is not
    /// unfolded here, because `Named` is opaque; `Text where p` gives `Text`.
    pub fn strip_claims(&self) -> &Ty {
        match self {
            Ty::Where(base, _) => base.strip_claims(),
            t => t,
        }
    }

    /// The type of the keys, of what is looked up by one.
    pub fn key(&self) -> Option<&Ty> {
        match self {
            Ty::Map(k, _) => Some(k),
            _ => None,
        }
    }

    /// The type of what an index gives.
    pub fn item(&self) -> Option<&Ty> {
        match self {
            Ty::Map(_, t) | Ty::List(t) | Ty::Array(t, _) => Some(t),
            _ => None,
        }
    }

    /// Whether a value of it is a function or has one inside: it is not compared, shown or written.
    pub fn holds_function(&self) -> bool {
        matches!(self, Ty::Func(..)) || self.inside().into_iter().any(Ty::holds_function)
    }

    /// The types written directly inside this one. A brand is not: an id holds no value of what it names.
    pub fn inside(&self) -> Vec<&Ty> {
        match self {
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
            | Ty::Param(_)
            | Ty::Id(_)
            | Ty::Trace(_) => Vec::new(),
            Ty::Qty(t, _)
            | Ty::Option(t)
            | Ty::List(t)
            | Ty::Set(t)
            | Ty::RangeOf(t)
            | Ty::Len(t, ..)
            | Ty::Where(t, _)
            | Ty::Replicated(t, _)
            | Ty::Atomic(t)
            | Ty::Array(t, _) => vec![t],
            Ty::Named(_, args) => args.iter().filter_map(TyArg::ty).collect(),
            Ty::Map(k, v) => vec![k, v],
            Ty::Tuple(ts) => ts.iter().collect(),
            Ty::Range(r) => vec![&r.base],
            Ty::Func(params, result) => params.iter().chain([&**result]).collect(),
        }
    }
}

impl<'a> From<&'a Ty> for Cow<'a, Ty> {
    fn from(t: &'a Ty) -> Self {
        Cow::Borrowed(t)
    }
}

impl TyArg {
    pub fn ty(&self) -> Option<&Ty> {
        match self {
            TyArg::Ty(t) => Some(t),
            TyArg::Dim(_) | TyArg::Size(_) => None,
        }
    }
}

impl RangeTy {
    /// The bounds as whole numbers of the base unit; [`ArithError::Inexact`] when one is between two.
    pub fn whole(&self) -> Result<(i128, i128), ArithError> {
        Ok((self.lo.exactly(0)?, self.hi.exactly(0)?))
    }
}
