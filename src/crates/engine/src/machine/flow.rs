//! Flows: which moves between the variants of a sum are legal (card, Flows).

use crate::error::{Halt, Halted};
use crate::eval::Env;
use crate::interp::Interp;
use spec_lang_ir::{EntryMove, StateId};
use spec_lang_syntax::Span;

impl Interp<'_> {
    /// The moves the body certainly tries are legal, and the caller may take them, before any guard is asked.
    pub(crate) fn entry_moves(&mut self, _env: &mut Env, moves: &[EntryMove]) -> Halted<()> {
        moves.first().map_or(Ok(()), |m| Err(Halt::unsupported(m.place.span, "a move of a flow")))
    }

    /// A state was written: every place of a flow in it that has another variant now made a legal move.
    pub(crate) fn moved(&mut self, _state: StateId, span: Span) -> Halted<()> {
        if self.prog.flows.is_empty() { Ok(()) } else { Err(Halt::unsupported(span, "a move of a flow")) }
    }
}
