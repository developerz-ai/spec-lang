//! Members of `Bytes` and `Array`.

use super::Args;
use crate::error::{Halt, Halted};
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_syntax::Span;

impl Interp<'_> {
    pub(super) fn array_prop(&mut self, _v: &Value, name: &str, span: Span) -> Halted<Option<Value>> {
        Err(Halt::unsupported(span, format!("`.{name}` of Bytes or an Array")))
    }

    pub(super) fn array_method(&mut self, _v: &Value, name: &str, _args: Args, span: Span) -> Halted<Option<Value>> {
        Err(Halt::unsupported(span, format!("`.{name}(..)` of Bytes or an Array")))
    }
}
