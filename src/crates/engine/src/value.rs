//! Runtime values. Equality is structural on every value; the order is the
//! one `docs/idea/28-standard-library.md` fixes: `false < true`, numbers by
//! value, text by code point, records field by field, sums by declared
//! variant then fields, lists and tuples item by item.

use crate::world::World;
use spec_lang_ir::num::{Dim, F64, Ratio, Word};
use spec_lang_ir::{Date, ExprId, FlowId, LambdaId, Name, Regex, RuleId, TyArg, TypeId};
use spec_lang_world::List;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;

/// Values of two kinds are ordered as the kinds stand here. An `Atomic[T]` is its `T`.
#[derive(Clone, Debug)]
pub enum Value {
    Unit,
    Bool(bool),
    Int(i128),
    /// Inside the word's range.
    Word(Word, i128),
    Float(F64),
    /// `Decimal`, and the amount of a `Money`.
    Dec(Dec),
    /// In nanoseconds.
    Time(i128),
    /// A number with its unit or currency, neither missing and no `Qty` inside.
    Qty(Rc<Value>, Rc<Dim>),
    Id(i128),
    Date(Date),
    Text(Rc<str>),
    Url(Rc<str>),
    Token(Rc<str>),
    Bytes(Rc<[u8]>),
    Regex(Arc<Regex>),
    List(List<Value>),
    Array(List<Value>),
    Set(Rc<BTreeSet<Value>>),
    Map(Rc<BTreeMap<Value, Value>>),
    Tuple(Rc<[Value]>),
    /// `all(a: .., b: ..)`: names and values, as written.
    Group(Rc<Vec<(String, Value)>>),
    Record(TypeId, Rc<[Value]>),
    Variant(TypeId, u32, Rc<[Value]>),
    Range(Rc<RangeValue>),
    Func(Rc<Closure>),
    /// A refused reply in a trace, and what `try_call` caught.
    Failure(Rc<Failure>),
    /// What made a step of a trace: `t.steps[i].event`.
    Event(Rc<Event>),
    World(Rc<Snapshot>),
    Step(Rc<Step>),
    Trace(Rc<Trace>),
}

/// A `Decimal`. Two are equal and ordered by `value`.
#[derive(Clone, Copy, Debug)]
pub struct Dec {
    pub value: Ratio,
    /// How many digits after the point it is kept and shown with; `None`: it was never rounded.
    pub scale: Option<u32>,
}

/// `lo..=hi` or `lo..<hi`, over any type with an order.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RangeValue {
    pub lo: Value,
    pub hi: Value,
    pub inclusive: bool,
}

impl RangeValue {
    pub fn holds(&self, x: &Value) -> bool {
        self.lo <= *x && if self.inclusive { *x <= self.hi } else { *x < self.hi }
    }
}

/// A lambda with the locals it saw. No program compares two; the tools put calls in an order, by what a function is: the
/// place it is written at, and what it holds.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Closure {
    pub lambda: LambdaId,
    pub captured: Rc<Vec<(Name, Value)>>,
    /// The type arguments of the body it was made in.
    pub targs: Vec<TyArg>,
    /// What each `old(..)` of a `@post` around it was.
    pub olds: Vec<(ExprId, Value)>,
}

/// A failure: its error and the data it holds.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Failure {
    pub name: String,
    /// The type that declares the error; `None` for one that is only a name.
    pub ty: Option<TypeId>,
    pub data: Vec<Value>,
}

/// What made a step of a trace.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    /// A call, a delivery or a firing of a rule, the end of a task's run, or `crash`.
    Rule(RuleId),
    /// A flow's place stayed in a variant as long as the flow allows. Its arguments are the key of the place, if it has
    /// one, several as a tuple, and the variant it has then.
    Deadline { flow: FlowId, stand: u32, edge: u32 },
}

/// What happened, with the arguments of its rule in the order of the parameters.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Event {
    pub source: Source,
    pub args: Vec<Value>,
}

impl Event {
    pub fn call(rule: RuleId, args: Vec<Value>) -> Event {
        Event { source: Source::Rule(rule), args }
    }

    /// The rule it is of; `None` for a deadline.
    pub fn rule(&self) -> Option<RuleId> {
        match self.source {
            Source::Rule(r) => Some(r),
            Source::Deadline { .. } => None,
        }
    }
}

/// A world as a law sees it. Two are equal and ordered as [`World`]s are, whenever they were.
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub world: World,
    /// Its place among the worlds of the trace, those of the tail included.
    pub index: u32,
}

/// One step of a trace.
#[derive(Clone, Debug)]
pub struct Step {
    pub event: Value,
    /// The reply value, or [`Value::Failure`].
    pub reply: Value,
    /// When it happened, since the world began.
    pub at: i128,
    /// Its place in the trace.
    pub index: u32,
    pub before: Value,
    pub after: Value,
}

/// A whole trace: its steps and the world before and after each.
#[derive(Clone, Debug, Default)]
pub struct Trace {
    pub steps: Vec<Value>,
    pub states: Vec<Value>,
    pub tail: Tail,
}

/// What happens after the last step of a trace when nobody calls and nothing goes wrong. It is no part of the steps or
/// the states: only `eventually` and `within` read it.
#[derive(Clone, Debug, Default)]
pub struct Tail {
    /// The world after each commit.
    pub worlds: Vec<Snapshot>,
    /// Everything before this time, since the world began, has happened.
    pub end: i128,
    /// It came to rest: nothing can change any more.
    pub rest: bool,
    /// Nobody looked any further, for what happened holds too much.
    pub full: bool,
}

impl Value {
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

    pub fn text(s: &str) -> Value {
        Value::Text(Rc::from(s))
    }

    pub fn list(v: Vec<Value>) -> Value {
        Value::List(v.into())
    }

    fn rank(&self) -> u8 {
        match self {
            Value::Unit => 0,
            Value::Bool(_) => 1,
            Value::Int(_) => 2,
            Value::Word(..) => 3,
            Value::Float(_) => 4,
            Value::Dec(_) => 5,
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
            Value::Array(_) => 16,
            Value::Set(_) => 17,
            Value::Map(_) => 18,
            Value::Tuple(_) => 19,
            Value::Group(_) => 20,
            Value::Record(..) => 21,
            Value::Variant(..) => 22,
            Value::Range(_) => 23,
            Value::Func(_) => 24,
            Value::Failure(_) => 25,
            Value::Event(_) => 26,
            Value::World(_) => 27,
            Value::Step(_) => 28,
            Value::Trace(_) => 29,
        }
    }

    /// Whether it is a number that is no plain `Int`: `eval/number.rs` computes with it.
    pub(crate) fn is_measure(&self) -> bool {
        matches!(self, Value::Word(..) | Value::Float(_) | Value::Dec(_) | Value::Time(_) | Value::Qty(..))
    }

    /// Whether `==` is defined: everything but functions.
    pub fn comparable(&self) -> bool {
        match self {
            Value::Func(_) => false,
            Value::List(xs) | Value::Array(xs) => xs.iter().all(Value::comparable),
            Value::Tuple(xs) | Value::Record(_, xs) | Value::Variant(_, _, xs) => xs.iter().all(Value::comparable),
            Value::Group(xs) => xs.iter().all(|(_, x)| x.comparable()),
            Value::Map(m) => m.values().all(Value::comparable),
            Value::Unit
            | Value::Bool(_)
            | Value::Int(_)
            | Value::Word(..)
            | Value::Float(_)
            | Value::Dec(_)
            | Value::Time(_)
            | Value::Qty(..)
            | Value::Id(_)
            | Value::Date(_)
            | Value::Text(_)
            | Value::Url(_)
            | Value::Token(_)
            | Value::Bytes(_)
            | Value::Regex(_)
            | Value::Set(_)
            | Value::Range(_)
            | Value::Failure(_)
            | Value::Event(_)
            | Value::World(_)
            | Value::Step(_)
            | Value::Trace(_) => true,
        }
    }
}

/// What two values hold, one in the other's place. Every value is equal to itself, so nobody looks into one that both share.
fn shared<T: Ord + ?Sized>(a: &Rc<T>, b: &Rc<T>) -> Ordering {
    if Rc::ptr_eq(a, b) { Ordering::Equal } else { a.cmp(b) }
}

impl Ord for Value {
    fn cmp(&self, other: &Self) -> Ordering {
        use Value::*;
        match (self, other) {
            (Unit, Unit) => Ordering::Equal,
            (Bool(a), Bool(b)) => a.cmp(b),
            (Int(a), Int(b)) | (Time(a), Time(b)) | (Id(a), Id(b)) => a.cmp(b),
            (Word(w, a), Word(v, b)) => w.cmp(v).then(a.cmp(b)),
            (Float(a), Float(b)) => a.cmp(b),
            (Dec(a), Dec(b)) => a.value.cmp(&b.value),
            (Qty(a, u), Qty(b, v)) => u.cmp(v).then_with(|| a.cmp(b)),
            (Date(a), Date(b)) => a.cmp(b),
            (Text(a), Text(b)) | (Url(a), Url(b)) | (Token(a), Token(b)) => a.cmp(b),
            (Bytes(a), Bytes(b)) => a.cmp(b),
            (Regex(a), Regex(b)) => a.text.cmp(&b.text),
            (List(a), List(b)) | (Array(a), Array(b)) => a.cmp(b),
            (Set(a), Set(b)) => shared(a, b),
            (Map(a), Map(b)) => shared(a, b),
            (Tuple(a), Tuple(b)) => shared(a, b),
            (Group(a), Group(b)) => a.cmp(b),
            (Record(t, a), Record(u, b)) => t.cmp(u).then_with(|| shared(a, b)),
            (Variant(t, x, a), Variant(u, y, b)) => t.cmp(u).then(x.cmp(y)).then_with(|| shared(a, b)),
            (Range(a), Range(b)) => a.cmp(b),
            (Func(a), Func(b)) => shared(a, b),
            (Failure(a), Failure(b)) => a.cmp(b),
            (Event(a), Event(b)) => a.cmp(b),
            (World(a), World(b)) => a.world.cmp(&b.world),
            (Step(a), Step(b)) => {
                (&a.event, &a.reply, &a.before, &a.after).cmp(&(&b.event, &b.reply, &b.before, &b.after))
            }
            (Trace(a), Trace(b)) => (&a.steps, &a.states).cmp(&(&b.steps, &b.states)),
            // Two kinds. The test `every_kind_is_ordered_by_what_it_holds` fails for a kind that has no line above.
            _ => self.rank().cmp(&other.rank()),
        }
    }
}

impl PartialOrd for Value {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        // What is compared most, each step of a trace with the one before it.
        match (self, other) {
            (Value::Int(a), Value::Int(b)) => a == b,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            _ => self.cmp(other) == Ordering::Equal,
        }
    }
}

impl Eq for Value {}

#[cfg(test)]
mod tests {
    use super::*;
    use spec_lang_ir::num::DimAtom;
    use spec_lang_world::Automaton;

    #[test]
    fn order_is_the_library_order() {
        assert!(Value::Bool(false) < Value::Bool(true));
        assert!(Value::text("B") < Value::text("a"), "code point order");
        let t = TypeId(1);
        let a = Value::Variant(t, 0, Rc::new([Value::Int(9)]));
        let b = Value::Variant(t, 1, Rc::new([]));
        assert!(a < b, "declared variant order first");
        assert_eq!(Value::list(vec![Value::Int(1)]), Value::list(vec![Value::Int(1)]));
    }

    /// Two values of every kind but `Unit`, the smaller first.
    fn pairs() -> Vec<(Value, Value)> {
        let int = Value::Int;
        let items = |n| [int(n)].into_iter().collect();
        let parts = |n| -> Rc<[Value]> { Rc::new([int(n)]) };
        let t = TypeId(0);
        let world = |n| World::new(vec![int(n)]);
        let snapshot = |n| Value::World(Rc::new(Snapshot { world: world(n), index: 0 }));
        let step =
            |n| Step { event: Value::Unit, reply: int(n), at: 0, index: 0, before: Value::Unit, after: Value::Unit };
        let dec = |n| Value::Dec(Dec { value: Ratio::from(n), scale: None });
        let metres = Rc::new(Dim::product([(DimAtom::Base(spec_lang_ir::num::Base::M), 1)]).unwrap_or_default());
        let automaton = || Automaton { classes: Vec::new(), next: Vec::new(), accept: Vec::new() };
        let regex = |s: &str| Value::Regex(Arc::new(Regex { text: s.into(), automaton: automaton() }));
        let date = |day| Value::Date(Date::of(2026, 1, day).unwrap());
        let closure = |n| {
            Value::Func(Rc::new(Closure {
                lambda: LambdaId(0),
                captured: Rc::new(vec![(Name::new("n"), int(n))]),
                targs: Vec::new(),
                olds: Vec::new(),
            }))
        };
        let two = |make: &dyn Fn(i128) -> Value| (make(1), make(2));
        vec![
            (Value::Bool(false), Value::Bool(true)),
            two(&int),
            two(&|n| Value::Word(Word::U8, n)),
            (Value::Float(F64::new(1.0)), Value::Float(F64::new(2.0))),
            two(&dec),
            two(&Value::Time),
            two(&|n| Value::Qty(Rc::new(int(n)), metres.clone())),
            two(&Value::Id),
            (date(1), date(2)),
            (Value::text("a"), Value::text("b")),
            (Value::Url("a".into()), Value::Url("b".into())),
            (Value::Token("a".into()), Value::Token("b".into())),
            (Value::Bytes([1].into()), Value::Bytes([2].into())),
            (regex("a"), regex("b")),
            two(&|n| Value::List(items(n))),
            two(&|n| Value::Array(items(n))),
            two(&|n| Value::Set(Rc::new([int(n)].into()))),
            two(&|n| Value::Map(Rc::new([(int(0), int(n))].into()))),
            two(&|n| Value::Tuple(parts(n))),
            two(&|n| Value::Group(Rc::new(vec![("a".into(), int(n))]))),
            two(&|n| Value::Record(t, parts(n))),
            two(&|n| Value::Variant(t, 0, parts(n))),
            two(&|n| Value::Range(Rc::new(RangeValue { lo: int(0), hi: int(n), inclusive: true }))),
            two(&closure),
            two(&|n| Value::Failure(Rc::new(Failure { name: "E".into(), ty: None, data: vec![int(n)] }))),
            two(&|n| Value::Event(Rc::new(Event::call(RuleId(0), vec![int(n)])))),
            two(&snapshot),
            two(&|n| Value::Step(Rc::new(step(n)))),
            two(&|n| Value::Trace(Rc::new(Trace { steps: vec![int(n)], ..Trace::default() }))),
        ]
    }

    #[test]
    fn every_kind_is_ordered_by_what_it_holds() {
        let pairs = pairs();
        let ranks: Vec<u8> = pairs.iter().map(|(a, _)| a.rank()).collect();
        let kinds = Value::Trace(Rc::default()).rank();
        assert_eq!(ranks, (1..=kinds).collect::<Vec<_>>(), "a kind without a pair, or out of order");
        for (a, b) in &pairs {
            assert!(a < b && b > a && a == a && a != b, "{a:?} and {b:?}");
        }
        assert!(pairs.windows(2).all(|w| w[0].1 < w[1].0), "a later kind is greater");
    }

    /// Money is worth the same however many digits it is kept with, and a world is the same whenever it was.
    #[test]
    fn how_a_value_came_to_be_is_no_part_of_it() {
        let dec = |scale| Value::Dec(Dec { value: Ratio::from(1), scale });
        assert_eq!(dec(Some(2)), dec(None));
        let at = |now, index| Value::World(Rc::new(Snapshot { world: World { now, ..World::new(vec![]) }, index }));
        assert_eq!(at(0, 0), at(5, 1));
    }
}
