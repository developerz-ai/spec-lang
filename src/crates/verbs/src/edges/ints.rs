//! The numbers inside the arguments and the world of a call, each at its place, to be moved one by one.

use crate::numbers::{of_steps, steps};
use spec_lang_engine::{Value, World};
use spec_lang_world::kept::size;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

/// One call: its arguments, the world where it is not the initial one, and the time when a rule that reads the clock is
/// called.
#[derive(Clone, Debug)]
pub(super) struct Case {
    pub(super) args: Vec<Value>,
    pub(super) world: Option<World>,
    pub(super) now: Option<Value>,
}

/// Where a number stands: in an argument, the time or a state, and the how-many-eth of that value it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Leaf {
    pub(super) of: Of,
    nth: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Of {
    Arg(usize),
    Now,
    State(usize),
}

impl Case {
    /// Those of the arguments first: what a caller says is easier to move than what the world holds.
    pub(super) fn leaves(&self) -> Vec<Leaf> {
        let all = |of: fn(usize) -> Of, values: &[Value]| {
            let each = values.iter().enumerate();
            each.flat_map(|(i, v)| (0..count(v)).map(move |nth| Leaf { of: of(i), nth })).collect::<Vec<_>>()
        };
        let world = self.world.as_ref().map(|w| all(Of::State, &w.states)).unwrap_or_default();
        let now = self.now.iter().map(|_| Leaf { of: Of::Now, nth: 0 }).collect();
        [all(Of::Arg, &self.args), now, world].concat()
    }

    fn value(&self, of: Of) -> Option<&Value> {
        match of {
            Of::Arg(i) => self.args.get(i),
            Of::Now => self.now.as_ref(),
            Of::State(i) => self.world.as_ref()?.states.get(i),
        }
    }

    /// The number there.
    pub(super) fn number(&self, leaf: Leaf) -> Option<Value> {
        let mut found = None;
        let mut nth = 0;
        each(self.value(leaf.of)?, &mut |v, _| {
            if nth == leaf.nth {
                found = Some(v.clone());
            }
            nth += 1;
            None
        });
        found
    }

    /// The same call with so many steps there. A number that its kind does not have leaves it as it is.
    pub(super) fn with(&self, leaf: Leaf, to: i128) -> Case {
        let mut out = self.clone();
        let mut nth = 0;
        let Some(v) = self.value(leaf.of) else { return out };
        let v = each(v, &mut |_, _| {
            nth += 1;
            (nth == leaf.nth + 1).then_some(to)
        });
        match (leaf.of, &mut out.world) {
            (Of::Arg(i), _) => out.args[i] = v,
            (Of::Now, _) => out.now = Some(v),
            (Of::State(i), Some(world)) => world.states[i] = v,
            (Of::State(_), None) => {}
        }
        out
    }
}

/// A question with a number that is the same for equal ones.
pub(super) trait Numbered: Clone {
    fn number(&self) -> u64;
    /// The bytes that it holds.
    fn size(&self) -> u64;
    fn is(&self, other: &Self) -> bool;
}

impl Numbered for World {
    /// A law may ask for the time of a world, which is no part of what makes two of them equal.
    fn is(&self, other: &World) -> bool {
        self.now == other.now && self == other
    }

    fn number(&self) -> u64 {
        let mut all = DefaultHasher::new();
        self.states.iter().for_each(|v| add(v, &mut all));
        all.finish()
    }

    fn size(&self) -> u64 {
        size_of::<World>() as u64 + self.states.iter().map(size).sum::<u64>()
    }
}

impl Numbered for Case {
    fn is(&self, other: &Case) -> bool {
        let is_there = match (&self.world, &other.world) {
            (Some(a), Some(b)) => a.is(b),
            (a, b) => a.is_none() && b.is_none(),
        };
        is_there && self.now == other.now && self.args == other.args
    }

    fn number(&self) -> u64 {
        let mut all = DefaultHasher::new();
        self.args.iter().chain(&self.now).for_each(|v| add(v, &mut all));
        self.world.as_ref().map(World::number).hash(&mut all);
        all.finish()
    }

    fn size(&self) -> u64 {
        size_of::<Case>() as u64 + self.args.iter().map(size).sum::<u64>() + self.world.as_ref().map_or(0, World::size)
    }
}

/// What a parameter or a state holds. Of anything else nothing is told: two that differ in it have one number.
fn add(v: &Value, all: &mut DefaultHasher) {
    if let Some(n) = steps(v) {
        return n.hash(all);
    }
    let mut each = |xs: &mut dyn ExactSizeIterator<Item = &Value>| {
        xs.len().hash(all);
        xs.for_each(|x| add(x, all));
    };
    match v {
        Value::List(xs) | Value::Array(xs) => each(&mut xs.iter()),
        Value::Tuple(xs) | Value::Record(_, xs) => each(&mut xs.iter()),
        Value::Variant(_, tag, xs) => {
            each(&mut xs.iter());
            tag.hash(all);
        }
        Value::Set(xs) => xs.iter().for_each(|x| add(x, all)),
        Value::Map(m) => m.iter().for_each(|(k, x)| {
            add(k, all);
            add(x, all);
        }),
        Value::Id(n) => n.hash(all),
        Value::Bool(b) => b.hash(all),
        Value::Text(t) | Value::Url(t) | Value::Token(t) => t.hash(all),
        Value::Bytes(b) => b.hash(all),
        Value::Float(x) => x.hash(all),
        _ => {}
    }
}

fn count(v: &Value) -> usize {
    let mut n = 0;
    each(v, &mut |_, _| {
        n += 1;
        None
    });
    n
}

/// `v` with every number of so many steps as `to` says, but for the keys of a map and the elements of a set: those say
/// which entry it is.
fn each(v: &Value, to: &mut dyn FnMut(&Value, i128) -> Option<i128>) -> Value {
    if let Some(n) = steps(v) {
        return to(v, n).and_then(|n| of_steps(v, n)).unwrap_or_else(|| v.clone());
    }
    let mut all = |xs: &[Value]| xs.iter().map(|x| each(x, to)).collect::<Vec<_>>();
    match v {
        Value::List(xs) => Value::List(xs.iter().map(|x| each(x, to)).collect()),
        Value::Tuple(xs) => Value::Tuple(all(xs).into()),
        Value::Record(t, xs) => Value::Record(*t, all(xs).into()),
        Value::Variant(t, tag, xs) => Value::Variant(*t, *tag, all(xs).into()),
        Value::Map(m) => Value::Map(Rc::new(m.iter().map(|(k, x)| (k.clone(), each(x, to))).collect())),
        v => v.clone(),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use spec_lang_ir::num::F64;

    /// Calls with one number are compared one by one, so those that differ in one argument, of whatever type, have two.
    #[test]
    fn two_calls_that_differ_have_two_numbers() {
        let of = |v: Value| Case { args: vec![v], world: None, now: None };
        let text = |t: &str| -> [Value; 3] { [Value::Text(t.into()), Value::Url(t.into()), Value::Token(t.into())] };
        let more = |t: &str, x: f64| {
            let whole = Value::Int(x as i128);
            [Value::Bytes(t.as_bytes().into()), Value::Float(F64::new(x)), Value::Array(vec![whole].into())]
        };
        let (a, b) = ([text("a"), more("a", 1.0)].concat(), [text("b"), more("b", 2.0)].concat());
        for (a, b) in a.into_iter().zip(b) {
            let (a, b) = (of(a), of(b));
            assert!(!a.is(&b) && a.is(&a.clone()));
            let number = |case: &Case| Numbered::number(case);
            assert_ne!(number(&a), number(&b), "{a:?} and {b:?}");
            assert_eq!(number(&a), number(&a.clone()));
        }
    }
}
