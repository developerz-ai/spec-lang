//! What only a range has.

use crate::error::{Halt, Halted};
use crate::eval::ops::overflow;
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_syntax::Span;

impl Interp<'_> {
    pub(super) fn range_prop(&self, v: &Value, name: &str, span: Span) -> Halted<Option<Value>> {
        Ok(match name {
            "size" => match v {
                Value::Range(r) if let (Value::Int(lo), Value::Int(hi)) = (&r.lo, &r.hi) => {
                    let more = |n: i128| n.checked_add(r.inclusive.into());
                    let size = if hi < lo { Some(0) } else { hi.checked_sub(*lo).and_then(more) };
                    Some(Value::Int(size.ok_or_else(|| overflow(span))?))
                }
                _ => return Err(Halt::unsupported(span, "the size of a range that is not of Int")),
            },
            "list" => Some(Value::List(self.all_items(v.clone(), span)?)),
            _ => None,
        })
    }
}
