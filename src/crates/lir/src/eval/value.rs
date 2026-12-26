//! Runtime values of the LIR evaluator. Equality is structural; the order is
//! the value order of `docs/idea/28-standard-library.md`: `false < true`,
//! numbers by value, text by code point, records field by field, sums by
//! declared variant then fields, lists and tuples item by item. Values of
//! different kinds order by kind (only traces mix kinds; the order between
//! them is the engine's).

use super::machine::Halt;
use crate::node::{Lambda, LambdaBody};
use crate::program::Pattern;
use crate::ty::{DTy, LTy};
use spec_lang_diag::{Diag, Severity};
use spec_lang_ir::num::{Dim, F64, Ratio, Word};
use spec_lang_ir::{Date, RuleId, TypeId};
use spec_lang_syntax::Span;
use spec_lang_world::table::Table;
use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub enum Value<'l> {
    Unit,
    Bool(bool),
    Int(i128),
    /// Nanoseconds.
    Time(i128),
    /// In units of the last of so many digits after the point.
    Decimal(i128, u32),
    /// A decimal nobody has rounded.
    Exact(Ratio),
    Float(F64),
    Word(Word, i128),
    /// A `Decimal`, an `Exact` or a `Float`, with a unit.
    Qty(Rc<Value<'l>>, Rc<Dim>),
    Id(i128),
    /// Days since 1970-01-01.
    Date(i128),
    Text(Rc<str>),
    Url(Rc<str>),
    Token(Rc<str>),
    Bytes(Rc<[u8]>),
    Regex(&'l Pattern),
    List(Rc<Vec<Value<'l>>>),
    Set(Rc<BTreeSet<Value<'l>>>),
    Map(Table<Value<'l>, Value<'l>>),
    Tuple(Rc<Vec<Value<'l>>>),
    Record(TypeId, Rc<Vec<Value<'l>>>),
    /// A sum value; `Option` and a trace reply (`Result`) too.
    Variant(TypeId, u32, Rc<Vec<Value<'l>>>),
    Range(Rc<Bounds<'l>>),
    Func(Rc<Closure<'l>>),
    Failure(Rc<Failure<'l>>),
    Event(Rc<Event<'l>>),
    World(Rc<World<'l>>),
    Step(Rc<Step<'l>>),
    Trace(Rc<Trace<'l>>),
}

/// `lo..=hi`, or `lo..<hi`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Bounds<'l> {
    pub lo: Value<'l>,
    pub hi: Value<'l>,
    pub inclusive: bool,
}

impl<'l> Bounds<'l> {
    pub fn holds(&self, x: &Value<'l>) -> bool {
        *x >= self.lo && if self.inclusive { *x <= self.hi } else { *x < self.hi }
    }

    /// The ends of a range of `Int`.
    pub fn whole(&self) -> Option<(i128, i128)> {
        if let (Value::Int(lo), Value::Int(hi)) = (&self.lo, &self.hi) { Some((*lo, *hi)) } else { None }
    }
}

/// A lambda and the values of the locals it captured. No program compares two; where one has to come first it is by what
/// a function is: the place it is written at, and what it holds.
#[derive(Debug)]
pub struct Closure<'l> {
    pub lambda: &'l Lambda,
    pub captured: Vec<(Rc<str>, Value<'l>)>,
}

impl Closure<'_> {
    fn place(&self) -> (u32, u32, u32) {
        let Span { file, lo, hi } = match &self.lambda.body {
            LambdaBody::Expr(e) => e.span,
            LambdaBody::Block(b) => b.span,
        };
        (file.0, lo, hi)
    }
}

impl Ord for Closure<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.place(), &self.captured).cmp(&(other.place(), &other.captured))
    }
}

impl PartialOrd for Closure<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Closure<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Closure<'_> {}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Failure<'l> {
    pub name: String,
    pub data: Vec<Value<'l>>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Event<'l> {
    pub rule: RuleId,
    pub args: Vec<Value<'l>>,
}

/// Two are equal, and ordered, by their states: when each came to be is not a part of it.
#[derive(Clone, Debug)]
pub struct World<'l> {
    /// Every state, by `StateId`.
    pub states: Vec<Value<'l>>,
    /// Nanoseconds since the world began.
    pub at: i128,
    /// Its place among the worlds of its trace; 0 is the start.
    pub index: usize,
}

#[derive(Clone, Debug)]
pub struct Step<'l> {
    pub event: Value<'l>,
    pub reply: Value<'l>,
    pub before: Value<'l>,
    pub after: Value<'l>,
    /// Nanoseconds since the world began.
    pub at: i128,
    /// Its place in the trace; the first is 0.
    pub index: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Trace<'l> {
    pub steps: Vec<Value<'l>>,
    pub states: Vec<Value<'l>>,
    pub tail: Tail<'l>,
}

/// What comes after the last step of a trace when nobody calls any more and nothing goes wrong. Only `eventually` and
/// `within` see it. The default says that nobody looked.
#[derive(Clone, Debug, Default)]
pub struct Tail<'l> {
    /// The world after each thing that happened.
    pub worlds: Vec<Value<'l>>,
    /// All that happens before this time is in `worlds`.
    pub end: i128,
    /// Nothing happens any more that would change anything.
    pub rest: bool,
    /// Nobody looked any further, for what happened holds too much.
    pub full: bool,
}

impl<'l> Value<'l> {
    /// The items or bytes that whoever makes this value writes; none for one that is no text and no collection.
    pub(crate) fn size_of_copy(&self) -> usize {
        match self {
            Value::Text(t) => t.len(),
            Value::Bytes(b) => b.len(),
            Value::List(xs) => xs.len(),
            Value::Set(xs) => xs.len(),
            Value::Map(m) => m.len(),
            _ => 0,
        }
    }

    pub fn text(s: &str) -> Self {
        Value::Text(Rc::from(s))
    }

    pub fn list(v: Vec<Value<'l>>) -> Self {
        Value::List(Rc::new(v))
    }

    /// The number or the text without what its type says of it: what a primitive computes with.
    pub fn bare(&self) -> Value<'l> {
        match self {
            Value::Time(n) | Value::Id(n) | Value::Date(n) | Value::Word(_, n) | Value::Decimal(n, _) => Value::Int(*n),
            Value::Url(t) | Value::Token(t) => Value::Text(t.clone()),
            Value::Qty(x, _) => x.bare(),
            _ => self.clone(),
        }
    }

    /// `self`, a number or a text, as a `ty`. `None`: a word does not hold it, or the calendar has no such day.
    pub fn dressed(self, ty: &LTy) -> Option<Self> {
        Some(match (ty, self) {
            (LTy::Time, Value::Int(n)) => Value::Time(n),
            (LTy::Id(_), Value::Int(n)) => Value::Id(n),
            (LTy::Date, Value::Int(n)) => return Date::from_days(n).map(|_| Value::Date(n)),
            (LTy::Url, Value::Text(t)) => Value::Url(t),
            (LTy::Token, Value::Text(t)) => Value::Token(t),
            (LTy::Decimal { scale }, Value::Int(n)) => Value::Decimal(n, *scale),
            (LTy::Word(w), Value::Int(n)) => {
                return ((*w).min()..=(*w).max()).contains(&n).then_some(Value::Word(*w, n));
            }
            (LTy::Qty(of, unit), x) => Value::Qty(Rc::new(x.dressed(of)?), Rc::new(unit.clone())),
            (_, x) => x,
        })
    }

    /// The engine's, which leaves room for the kinds that are not here.
    fn rank(&self) -> u8 {
        match self {
            Value::Unit => 0,
            Value::Bool(_) => 1,
            Value::Int(_) => 2,
            Value::Word(..) => 3,
            Value::Float(_) => 4,
            Value::Decimal(..) | Value::Exact(_) => 5,
            Value::Time(_) => 6,
            Value::Qty(..) => 7,
            Value::Id(_) => 8,
            Value::Date(_) => 9,
            Value::Text(_) => 10,
            Value::Url(_) => 11,
            Value::Token(_) => 12,
            Value::Bytes(_) => 13,
            Value::Regex(_) => 14,
            Value::List(_) => 15,
            Value::Set(_) => 17,
            Value::Map(_) => 18,
            Value::Tuple(_) => 19,
            Value::Record(..) => 21,
            Value::Variant(..) => 22,
            Value::Range(..) => 23,
            Value::Func(_) => 24,
            Value::Failure(_) => 25,
            Value::Event(_) => 26,
            Value::World(_) => 27,
            Value::Step(_) => 28,
            Value::Trace(_) => 29,
        }
    }
}

impl Ord for Value<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        use Value::*;
        match (self, other) {
            (Unit, Unit) => Ordering::Equal,
            (Bool(a), Bool(b)) => a.cmp(b),
            (Int(a), Int(b)) | (Time(a), Time(b)) | (Id(a), Id(b)) | (Date(a), Date(b)) => a.cmp(b),
            // One type has one scale, one width and one unit.
            (Decimal(a, s), Decimal(b, t)) => a.cmp(b).then(s.cmp(t)),
            (Exact(a), Exact(b)) => a.cmp(b),
            (Float(a), Float(b)) => a.cmp(b),
            (Word(v, a), Word(w, b)) => a.cmp(b).then(v.cmp(w)),
            (Qty(a, _), Qty(b, _)) => a.cmp(b),
            (Text(a), Text(b)) | (Url(a), Url(b)) | (Token(a), Token(b)) => a.cmp(b),
            (Bytes(a), Bytes(b)) => a.cmp(b),
            (Regex(a), Regex(b)) => a.text.cmp(&b.text),
            (List(a), List(b)) | (Tuple(a), Tuple(b)) => a.cmp(b),
            (World(a), World(b)) => a.states.cmp(&b.states),
            (Set(a), Set(b)) => a.cmp(b),
            (Map(a), Map(b)) => a.cmp(b),
            (Record(t, a), Record(u, b)) => t.cmp(u).then_with(|| a.cmp(b)),
            (Variant(t, x, a), Variant(u, y, b)) => t.cmp(u).then(x.cmp(y)).then_with(|| a.cmp(b)),
            (Range(a), Range(b)) => a.cmp(b),
            (Func(a), Func(b)) => a.cmp(b),
            (Failure(a), Failure(b)) => a.cmp(b),
            (Event(a), Event(b)) => a.cmp(b),
            (Step(a), Step(b)) => {
                (&a.event, &a.reply, &a.before, &a.after, a.at).cmp(&(&b.event, &b.reply, &b.before, &b.after, b.at))
            }
            (Trace(a), Trace(b)) => (&a.steps, &a.states).cmp(&(&b.steps, &b.states)),
            _ => self.rank().cmp(&other.rank()),
        }
    }
}

impl PartialOrd for Value<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Value<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Value<'_> {}

/// A type the evaluator has no values of.
pub(super) fn new_type<'l>(ty: &DTy) -> Halt<'l> {
    Diag::new(Severity::Error, "E-UNSUPPORTED", format!("unsupported: a value of the type {ty:?}")).into()
}
