//! Map.

use super::Args;
use crate::interp::Interp;
use crate::value::Value;
use std::collections::BTreeMap;

pub(super) fn map_prop(m: &BTreeMap<Value, Value>, name: &str) -> Option<Value> {
    match name {
        "size" => Some(Value::Int(m.len() as i128)),
        "keys" => Some(Value::list(m.keys().cloned().collect())),
        "values" => Some(Value::list(m.values().cloned().collect())),
        _ => None,
    }
}

impl Interp<'_> {
    pub(super) fn map_method(&self, m: &BTreeMap<Value, Value>, name: &str, args: &Args) -> Option<Value> {
        match (name, args.as_slice()) {
            ("get", [(None, k)]) => Some(self.option(m.get(k).cloned())),
            _ => None,
        }
    }
}
