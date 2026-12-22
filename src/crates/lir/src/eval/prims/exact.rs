//! `exact.*` and what rounds one: decimals before somebody rounds them.

use super::unsupported;
use crate::eval::machine::Halted;
use crate::eval::value::Value;
use crate::prim::Prim;
use spec_lang_syntax::Span;

pub(super) fn apply<'l>(op: Prim, _a: &[Value<'l>], span: Span) -> Halted<'l, Value<'l>> {
    Err(unsupported(op, span))
}
