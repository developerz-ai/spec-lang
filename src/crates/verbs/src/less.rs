//! Smaller values: what a question is made of until it is as small as it gets.

use crate::numbers::{of_steps, steps};
use spec_lang_engine::Value;
use spec_lang_testing::Sampler;
use std::rc::Rc;

/// `v` with `to` wherever it holds `from`.
pub(crate) fn instead(v: &Value, from: &Value, to: &Value) -> Value {
    let one = |x: &Value| instead(x, from, to);
    let all = |xs: &[Value]| xs.iter().map(one).collect::<Vec<_>>();
    match v {
        v if v == from => to.clone(),
        Value::List(xs) => Value::List(xs.iter().map(one).collect()),
        Value::Tuple(xs) => Value::Tuple(all(xs).into()),
        Value::Record(t, xs) => Value::Record(*t, all(xs).into()),
        Value::Variant(t, tag, xs) => Value::Variant(*t, *tag, all(xs).into()),
        Value::Set(xs) => Value::Set(Rc::new(xs.iter().map(|x| instead(x, from, to)).collect())),
        Value::Map(m) => {
            Value::Map(Rc::new(m.iter().map(|(k, x)| (instead(k, from, to), instead(x, from, to))).collect()))
        }
        v => v.clone(),
    }
}

/// Whether it is worth making smaller wherever it stands at once: a number or a text, which one call puts under a key and
/// another finds there.
pub(crate) fn is_simple(v: &Value) -> bool {
    matches!(v, Value::Text(_)) || steps(v).is_some()
}

/// Smaller values, the smallest first. A number comes nearer to where the two stop differing by half of the way at a
/// time, one step last, so the last of them is right beside it. Some of those of a text are taken by the patterns that
/// take it, in the program of `by`.
pub(crate) fn less(by: &Sampler<'_>, v: &Value) -> Vec<Value> {
    let Some(n) = steps(v) else { return by.smaller(v) };
    let first = if let Value::Int(_) = v { [0, 1, n.saturating_neg()].map(Value::Int).to_vec() } else { by.smaller(v) };
    let nearer = std::iter::successors(Some(n / 2), |far| Some(far / 2)).take_while(|far| *far != 0).map(|far| n - far);
    let is_less = |x: &Value| {
        let size = steps(x).map(i128::unsigned_abs);
        size < Some(n.unsigned_abs()) || (n < 0 && steps(x) == Some(n.saturating_neg()))
    };
    first.into_iter().chain(nearer.filter_map(|n| of_steps(v, n))).filter(is_less).collect()
}
