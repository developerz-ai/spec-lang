//! What a generated check asks of the rows of a `@cases` table (`docs/idea/09-extending.md`).

use crate::error::{Halt, Halted};
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_ir::EngineOp;
use spec_lang_syntax::Span;

impl Interp<'_> {
    /// `rows.identity`, `rows.removed`, and `handler.calls`: what a pretend was asked.
    pub(crate) fn rows(&mut self, op: EngineOp, _args: Vec<Value>, span: Span) -> Halted<Value> {
        Err(Halt::unsupported(span, format!("`{}`", op.symbol())))
    }
}
