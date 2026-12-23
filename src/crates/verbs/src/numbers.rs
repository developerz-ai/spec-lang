//! A number as how many of its smallest steps it is: an amount of money in cents, a decimal in units of its last digit,
//! a time in nanoseconds. A float has none, and neither has a decimal that nobody rounded.

use spec_lang_engine::{Dec, Value};
use spec_lang_ir::num::Ratio;
use std::rc::Rc;

pub(crate) fn steps(v: &Value) -> Option<i128> {
    match v {
        Value::Int(n) | Value::Word(_, n) | Value::Time(n) => Some(*n),
        Value::Dec(x) => x.value.exactly(x.scale?).ok(),
        Value::Qty(x, _) => steps(x),
        _ => None,
    }
}

/// So many steps as a number of the kind of `v`; `None` where that has no such number.
pub(crate) fn of_steps(v: &Value, n: i128) -> Option<Value> {
    Some(match v {
        Value::Int(_) => Value::Int(n),
        Value::Word(w, _) => {
            let w = *w;
            (w.min()..=w.max()).contains(&n).then_some(Value::Word(w, n))?
        }
        Value::Time(_) => Value::Time(n),
        Value::Dec(x) => {
            let value = Ratio::new(n, 10_i128.checked_pow(x.scale?)?).ok()?;
            Value::Dec(Dec { value, scale: x.scale })
        }
        Value::Qty(x, unit) => Value::Qty(Rc::new(of_steps(x, n)?), unit.clone()),
        _ => return None,
    })
}
