//! Map.

use super::Args;
use super::seq::Seq;
use crate::error::Halted;
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_syntax::Span;
use std::collections::BTreeMap;
use std::rc::Rc;

impl Interp<'_> {
    pub(super) fn map_prop(&self, m: &BTreeMap<Value, Value>, name: &str) -> Option<Value> {
        let entry =
            |(k, v): (&Value, &Value)| Value::Record(self.prog.core.ids.entry, Rc::new(vec![k.clone(), v.clone()]));
        match name {
            "size" => Some(Value::Int(m.len() as i128)),
            "keys" => Some(Value::list(m.keys().cloned().collect())),
            "values" => Some(Value::list(m.values().cloned().collect())),
            "entries" => Some(Value::list(m.iter().map(entry).collect())),
            _ => None,
        }
    }

    /// `filter` and `sort` are those of the values, in key order.
    pub(super) fn map_method(
        &mut self,
        m: &BTreeMap<Value, Value>,
        name: &str,
        args: Args,
        span: Span,
    ) -> Halted<Option<Value>> {
        match (name, args.as_slice()) {
            ("get", [Some(k)]) => Ok(Some(self.option(m.get(k).cloned()))),
            ("filter" | "sort", _) => {
                let values: Vec<Value> = m.values().cloned().collect();
                self.seq_method(Seq::List, &values, name, args, span)
            }
            _ => Ok(None),
        }
    }
}
