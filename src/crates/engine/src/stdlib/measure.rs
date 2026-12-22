//! Members of the numbers that are no `Int`: machine words, `Decimal`, `Money`, `Float`, `Time`, `Date`, units.

use super::Args;
use crate::error::{Halt, Halted};
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_syntax::Span;

impl Interp<'_> {
    pub(super) fn measure_prop(&mut self, _v: &Value, name: &str, span: Span) -> Halted<Option<Value>> {
        Err(Halt::unsupported(span, format!("`.{name}` of a number that is no Int")))
    }

    pub(super) fn measure_method(&mut self, _v: &Value, name: &str, _args: Args, span: Span) -> Halted<Option<Value>> {
        Err(Halt::unsupported(span, format!("`.{name}(..)` of a number that is no Int")))
    }
}
