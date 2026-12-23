//! What only a Set has.

use crate::value::Value;
use std::collections::BTreeSet;

pub(super) fn set_prop(xs: &BTreeSet<Value>, name: &str) -> Option<Value> {
    match name {
        "size" => Some(Value::Int(xs.len() as i128)),
        "list" => Some(Value::list(xs.iter().cloned().collect())),
        _ => None,
    }
}
