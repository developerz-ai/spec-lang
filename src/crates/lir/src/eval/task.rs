//! Tasks: steps done once and written to the journal of a run, and the branches of `all` and `race` (`README.md`, The
//! world).

use super::expr::unsupported;
use super::machine::{Env, Halted, Machine};
use super::value::Value;
use crate::node::Expr;

impl<'l> Machine<'l> {
    /// `Step`, `Look`, `All` and `Race`.
    pub(super) fn task_node(&mut self, _env: &mut Env<'l>, e: &'l Expr) -> Halted<'l, Value<'l>> {
        Err(unsupported(e))
    }
}
