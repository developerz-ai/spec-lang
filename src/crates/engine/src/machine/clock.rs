//! The time of a world. It moves only when a test says so, and then everything that falls due happens on the way (card,
//! Rules and effects).

use crate::error::{Halt, Halted};
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_ir::EngineOp;
use spec_lang_syntax::Span;

impl Interp<'_> {
    /// `clock.now()`, `clock.advance(d)`.
    pub(crate) fn clock(&mut self, op: EngineOp, _args: Vec<Value>, span: Span) -> Halted<Value> {
        Err(Halt::unsupported(span, format!("`{}`", op.symbol())))
    }
}
