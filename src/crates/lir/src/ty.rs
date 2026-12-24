//! The two kinds of type in the LIR.
//!
//! * [`LTy`]: the type of every expression, with claims erased. An alias is
//!   its base (`Title` is `Text`), a range type is what it is a range of,
//!   `T where p` is `T`. Records and sums stay nominal ([`LTy::Named`]).
//!   [`LTy::bare`] is what a runtime stores.
//! * [`DTy`]: a declared type, kept where a value is checked against it
//!   (parameters, results, fields, typed `let`s, state writes, `@given`
//!   values, generated values). It keeps ranges and claims: checking a value
//!   against a `DTy` is the LIR's `conform` (see `README.md`).

use spec_lang_ir::num::{Dim, F64, Word};
use spec_lang_ir::{Brand, RuleId, TypeId};

/// The type of an expression.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LTy {
    Unit,
    Bool,
    /// Exact. A printer picks a width and stops on overflow (`README.md`, Int).
    Int,
    /// Unicode text; sizes count code points.
    Text,
    /// Nanoseconds. Stored as `Int`.
    Time,
    /// `value * 10^scale`, stored as `Int`. `Money[USD]` is `Qty(Decimal { scale: 2 }, USD)`.
    Decimal {
        scale: u32,
    },
    /// A decimal nobody has rounded yet, an exact fraction. A type of the runtime, ordered by value.
    Exact,
    /// Stored as `Int`, inside the word's range.
    Word(Word),
    /// Stored as `Int`.
    Id(Brand),
    /// Days since 1970-01-01, stored as `Int`.
    Date,
    /// Stored as `Text`.
    Url,
    /// Stored as `Text`.
    Token,
    /// An index into [`crate::Lir::patterns`], stored as `Int`.
    Regex,
    /// binary64 with one NaN. A type of the runtime.
    Float,
    /// A type of the runtime.
    Bytes,
    /// Any data with its type. A type of the runtime.
    Data,
    /// A number with a unit: the same value as the type inside, which is `Int`, `Decimal`, `Exact` or `Float`. The unit
    /// is for `show`.
    Qty(Box<LTy>, Dim),
    /// A record, a sum, or the built-in `Option`/`Result` declared by name.
    Named(TypeId),
    Option(Box<LTy>),
    List(Box<LTy>),
    /// `Array[T, n]`: `n` items, never more and never fewer.
    Array(Box<LTy>, u64),
    /// `Atomic[T]`, a state or a field that several contexts change, each access one step in the order it names. `T` is a
    /// `Bool` or a word.
    Atomic(Box<LTy>),
    /// Ordered by the value order; iterates ascending.
    Set(Box<LTy>),
    /// Ordered by key; iterates in ascending key order.
    Map(Box<LTy>, Box<LTy>),
    Tuple(Vec<LTy>),
    /// What `try_call(x)` gives: `Ok(value)` or `Err(failure)`.
    Outcome(Box<LTy>),
    /// The value of `lo..=hi` / `lo..<hi` in an expression.
    Range(Box<LTy>),
    /// A lambda: parameter types and result.
    Func(Vec<LTy>, Box<LTy>),
    /// A call of one of these rules, as a trace records it (`s.event`).
    Event(Vec<RuleId>),
    /// A trace step's reply: `Ok(value)` or `Err(failure)`.
    Reply(Vec<RuleId>),
    /// A refusal: an error name and its data.
    Failure,
    /// One step of a trace over these rules.
    Step(Vec<RuleId>),
    /// Every state's value at one moment.
    World,
    /// A whole trace over these rules.
    Trace(Vec<RuleId>),
    /// The type of an expression that never gives a value (`fail E`, `?hole`).
    Never,
}

impl LTy {
    pub fn list(t: LTy) -> LTy {
        LTy::List(Box::new(t))
    }
    pub fn set(t: LTy) -> LTy {
        LTy::Set(Box::new(t))
    }
    pub fn option(t: LTy) -> LTy {
        LTy::Option(Box::new(t))
    }
    pub fn map(k: LTy, v: LTy) -> LTy {
        LTy::Map(Box::new(k), Box::new(v))
    }
    pub fn range(t: LTy) -> LTy {
        LTy::Range(Box::new(t))
    }
    pub fn func(params: Vec<LTy>, ret: LTy) -> LTy {
        LTy::Func(params, Box::new(ret))
    }

    /// What a runtime stores: a type that only labels an `Int` or a `Text` is that. Not inside a collection.
    pub fn bare(&self) -> &LTy {
        match self {
            LTy::Time | LTy::Decimal { .. } | LTy::Word(_) | LTy::Id(_) | LTy::Date | LTy::Regex => &LTy::Int,
            LTy::Url | LTy::Token => &LTy::Text,
            LTy::Qty(of, _) => of.bare(),
            LTy::Unit
            | LTy::Bool
            | LTy::Int
            | LTy::Text
            | LTy::Exact
            | LTy::Float
            | LTy::Bytes
            | LTy::Data
            | LTy::Named(_)
            | LTy::Option(_)
            | LTy::List(_)
            | LTy::Array(..)
            | LTy::Atomic(_)
            | LTy::Set(_)
            | LTy::Map(..)
            | LTy::Tuple(_)
            | LTy::Outcome(_)
            | LTy::Range(_)
            | LTy::Func(..)
            | LTy::Event(_)
            | LTy::Reply(_)
            | LTy::Failure
            | LTy::Step(_)
            | LTy::World
            | LTy::Trace(_)
            | LTy::Never => self,
        }
    }

    /// The types directly inside.
    pub fn inside(&self) -> Vec<&LTy> {
        match self {
            LTy::Option(t)
            | LTy::List(t)
            | LTy::Array(t, _)
            | LTy::Atomic(t)
            | LTy::Set(t)
            | LTy::Qty(t, _)
            | LTy::Outcome(t)
            | LTy::Range(t) => vec![t],
            LTy::Map(k, v) => vec![k, v],
            LTy::Tuple(ts) => ts.iter().collect(),
            LTy::Func(ps, r) => ps.iter().chain([&**r]).collect(),
            LTy::Unit
            | LTy::Bool
            | LTy::Int
            | LTy::Text
            | LTy::Time
            | LTy::Decimal { .. }
            | LTy::Exact
            | LTy::Word(_)
            | LTy::Id(_)
            | LTy::Date
            | LTy::Url
            | LTy::Token
            | LTy::Regex
            | LTy::Float
            | LTy::Bytes
            | LTy::Data
            | LTy::Named(_)
            | LTy::Event(_)
            | LTy::Reply(_)
            | LTy::Failure
            | LTy::Step(_)
            | LTy::World
            | LTy::Trace(_)
            | LTy::Never => Vec::new(),
        }
    }

    /// Whether a value of this type can be compared with `==` or kept in a
    /// `Set` or a `Map` key: everything except a function.
    pub fn comparable(&self) -> bool {
        !matches!(self, LTy::Func(..)) && self.inside().into_iter().all(LTy::comparable)
    }
}

/// What an instance of a generic declaration is of: a type, or the number that stands for a value parameter.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum GenericArg {
    Ty(LTy),
    /// `3` in `Bitmap[3]`.
    Size(i128),
}

impl GenericArg {
    pub fn ty(&self) -> Option<&LTy> {
        match self {
            GenericArg::Ty(t) => Some(t),
            GenericArg::Size(_) => None,
        }
    }
}

/// A claim, numbered by first use: an instance of a generic type has its own. Not the IR's. An index into
/// [`crate::Lir::claims`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ClaimId(pub u32);

impl ClaimId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// A declared type: what `conform` checks and what a generator draws from. An instance of a generic type is a type of
/// its own.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DTy {
    Unit,
    Bool,
    Int,
    Text,
    Time,
    Decimal {
        scale: u32,
    },
    /// `Decimal` without a scale.
    Exact,
    Word(Word),
    Id(Brand),
    Date,
    Url,
    Token,
    Regex,
    Float,
    Bytes,
    Data,
    Qty(Box<DTy>, Dim),
    /// A declared type by name: alias, record, sum or rule set.
    Named(TypeId),
    Option(Box<DTy>),
    List(Box<DTy>),
    /// `Array[T, n]`: its size is a part of the type, so of a value only the items are asked for more.
    Array(Box<DTy>, u64),
    Atomic(Box<DTy>),
    Set(Box<DTy>),
    Map(Box<DTy>, Box<DTy>),
    Tuple(Vec<DTy>),
    /// An `Int` in `lo..=hi` (inclusive) or `lo..<hi`.
    Range {
        lo: i128,
        hi: i128,
        inclusive: bool,
    },
    /// The same over another type stored as `Int`: `40ms..=60ms`, `0USD..=9USD`.
    Between {
        of: Box<DTy>,
        lo: i128,
        hi: i128,
        inclusive: bool,
    },
    /// The same over `Float`, with a unit or without.
    FloatRange {
        of: Box<DTy>,
        lo: F64,
        hi: F64,
        inclusive: bool,
    },
    /// `Text[1..=500]`, `Bytes[16]`: a size from `lo` to `hi`.
    Len {
        of: Box<DTy>,
        lo: u64,
        hi: u64,
    },
    /// The base, then the claim on `self`.
    Where(Box<DTy>, ClaimId),
    /// A parameter that is a function: checked by its type alone.
    Func(Vec<LTy>, Box<LTy>),
    /// `Trace[r | ...]`: a law parameter, never generated as a value.
    Trace(Vec<RuleId>),
    /// What `expand` made for itself, of any type: no program writes one, so there is nothing to check, and none is drawn.
    Unchecked(Box<LTy>),
}

impl DTy {
    /// The types directly inside. A function's are no declared types.
    pub fn inside(&self) -> Vec<&DTy> {
        match self {
            DTy::Option(t)
            | DTy::List(t)
            | DTy::Array(t, _)
            | DTy::Atomic(t)
            | DTy::Set(t)
            | DTy::Where(t, _)
            | DTy::Qty(t, _)
            | DTy::Between { of: t, .. }
            | DTy::FloatRange { of: t, .. }
            | DTy::Len { of: t, .. } => vec![t],
            DTy::Map(k, v) => vec![k, v],
            DTy::Tuple(ts) => ts.iter().collect(),
            DTy::Unit
            | DTy::Bool
            | DTy::Int
            | DTy::Text
            | DTy::Time
            | DTy::Decimal { .. }
            | DTy::Exact
            | DTy::Word(_)
            | DTy::Id(_)
            | DTy::Date
            | DTy::Url
            | DTy::Token
            | DTy::Regex
            | DTy::Float
            | DTy::Bytes
            | DTy::Data
            | DTy::Named(_)
            | DTy::Range { .. }
            | DTy::Func(..)
            | DTy::Trace(_)
            | DTy::Unchecked(_) => Vec::new(),
        }
    }
}
