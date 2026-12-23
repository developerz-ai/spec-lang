//! Int.

use super::Args;
use crate::value::Value;

pub(super) fn int_method(n: i128, name: &str, args: &Args) -> Option<Value> {
    let ints: Option<Vec<i128>> = args
        .iter()
        .map(|(k, v)| if k.is_none() { if let Value::Int(x) = v { Some(*x) } else { None } } else { None })
        .collect();
    match (name, ints?.as_slice()) {
        ("abs", []) => n.checked_abs().map(Value::Int),
        ("min", [b]) => Some(Value::Int(n.min(*b))),
        ("max", [b]) => Some(Value::Int(n.max(*b))),
        ("clamp", [lo, hi]) if lo <= hi => Some(Value::Int(n.clamp(*lo, *hi))),
        _ => None,
    }
}
