//! `@access`: who may call (card, Access).

use crate::error::{Halt, Halted};
use crate::eval::Env;
use crate::interp::Interp;
use spec_lang_ir::Guard;

impl Interp<'_> {
    /// Every clause holds of the caller, before anything else of the call is looked at.
    pub(crate) fn access(&mut self, _env: &mut Env, clauses: &[Guard]) -> Halted<()> {
        clauses.first().map_or(Ok(()), |c| Err(Halt::unsupported(c.span, "`@access`")))
    }
}
