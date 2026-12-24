//! What only a range has.

use crate::error::Halted;
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_syntax::Span;

impl Interp<'_> {
    pub(super) fn range_prop(&self, v: &Value, name: &str, span: Span) -> Halted<Option<Value>> {
        Ok(match name {
            "size" => Some(Value::Int(self.items(v.clone(), span)?.len() as i128)),
            "list" => Some(Value::list(self.all_items(v.clone(), span)?)),
            _ => None,
        })
    }
}
