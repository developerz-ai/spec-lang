//! Fresh identities, tokens and numbers: each a function of the seed and of how many came before, so a run repeats.

use crate::error::{Halt, Halted};
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_ir::EngineOp;
use spec_lang_syntax::Span;

impl Interp<'_> {
    /// `Id.fresh()`, `random.int(r)`, `random.token()`, `random.seed(n)`.
    pub(crate) fn random(&mut self, op: EngineOp, _args: Vec<Value>, span: Span) -> Halted<Value> {
        Err(Halt::unsupported(span, format!("`{}`", op.symbol())))
    }
}
