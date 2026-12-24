//! The numbers inside the arguments and the world of a call, each at its place, to be moved one by one.

use crate::numbers::{of_steps, steps};
use spec_lang_engine::{Value, World};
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
        Value::List(xs) => Value::List(Rc::new(all(xs))),
        Value::Tuple(xs) => Value::Tuple(all(xs).into()),
        Value::Record(t, xs) => Value::Record(*t, all(xs).into()),
        Value::Variant(t, tag, xs) => Value::Variant(*t, *tag, all(xs).into()),
        Value::Map(m) => Value::Map(Rc::new(m.iter().map(|(k, x)| (k.clone(), each(x, to))).collect())),
        v => v.clone(),
    }
}
