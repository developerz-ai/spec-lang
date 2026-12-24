//! Every value that some term has, once, by a number: two terms that give the same have the same numbers in a row.

use spec_lang_engine::{Halt, Halted, Value};
use std::collections::BTreeMap;

/// The number of a value.
pub(crate) type No = u32;

/// What a term gives that comes to no end: an error of the program and no failure of the language.
pub(crate) const STOPS: No = 0;

/// A collection with more items, or a text with more characters, is held to have no end.
const LARGE: usize = 200;

#[derive(Debug)]
pub(crate) struct Values {
    all: Vec<Value>,
    fails: Vec<bool>,
    numbers: BTreeMap<Value, No>,
}

impl Values {
    pub(crate) fn new() -> Values {
        // Nobody asks for the value of `STOPS`.
        Values { all: vec![Value::Unit], fails: vec![true], numbers: BTreeMap::new() }
    }

    pub(crate) fn number(&mut self, v: Value) -> No {
        if is_large(&v) || !v.comparable() {
            return STOPS;
        }
        if let Some(n) = self.numbers.get(&v) {
            return *n;
        }
        let Ok(n) = No::try_from(self.all.len()) else { return STOPS };
        self.fails.push(matches!(v, Value::Failure(_)));
        self.all.push(v.clone());
        self.numbers.insert(v, n);
        n
    }

    /// The number of what evaluating gave. A failure is a value here.
    pub(crate) fn of(&mut self, gave: Halted<Value>) -> No {
        match gave {
            Ok(v) => self.number(v),
            Err(Halt::Fail(f)) => self.number(Value::Failure(f)),
            Err(_) => STOPS,
        }
    }

    /// The value; that of a failure is the failure.
    pub(crate) fn get(&self, n: No) -> Option<&Value> {
        self.all.get(n as usize).filter(|_| n != STOPS)
    }

    /// Whether it is no value of the language.
    pub(crate) fn fails(&self, n: No) -> bool {
        self.fails.get(n as usize).copied().unwrap_or(true)
    }

    pub(crate) fn bool(&self, n: No) -> Option<bool> {
        if let Some(Value::Bool(b)) = self.get(n) { Some(*b) } else { None }
    }
}

fn is_large(v: &Value) -> bool {
    match v {
        Value::Text(t) => t.len() > LARGE,
        Value::List(xs) => xs.len() > LARGE,
        Value::Set(xs) => xs.len() > LARGE,
        Value::Map(m) => m.len() > LARGE,
        Value::Int(n) => n.unsigned_abs() > 1 << 80,
        _ => false,
    }
}
