//! What a test makes go wrong (card, Tests).

use crate::error::{Halt, Halted};
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_diag::Diag;
use spec_lang_ir::EngineOp;
use spec_lang_syntax::Span;

/// How many of the next calls each fault hits. They are no part of a world, so a test that starts where another ended has
/// none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Faults {
    /// The call is made and its reply is lost.
    pub drop_reply: u32,
    /// The call is not made.
    pub drop_request: u32,
    /// The call is made twice.
    pub duplicate: u32,
    /// The commit meets another one.
    pub conflict: u32,
}

impl Interp<'_> {
    /// `net.drop(..)`, `net.duplicate()`, `store.conflict()`, `crash()`.
    pub(crate) fn fault(&mut self, op: EngineOp, args: Vec<Value>, span: Span) -> Halted<Value> {
        let (EngineOp::StoreConflict, [Value::Int(n)]) = (op, args.as_slice()) else {
            return Err(Halt::unsupported(span, format!("`{}`", op.symbol())));
        };
        let more = u32::try_from(*n).map_err(|_| {
            let what = format!("`{}({n})`: a number of commits from 0 to {}", op.symbol(), u32::MAX);
            Diag::error("E-CLAIM", span, what)
        })?;
        let conflict = &mut self.machine.faults.conflict;
        *conflict = conflict.saturating_add(more);
        Ok(Value::Unit)
    }
}
