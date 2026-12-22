//! What a test makes go wrong (card, Tests).

use crate::error::{Halt, Halted};
use crate::interp::Interp;
use crate::value::Value;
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
    pub(crate) fn fault(&mut self, op: EngineOp, _args: Vec<Value>, span: Span) -> Halted<Value> {
        Err(Halt::unsupported(span, format!("`{}`", op.symbol())))
    }
}
