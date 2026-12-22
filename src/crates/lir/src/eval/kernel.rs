//! What happens between commits: the clock, the queue, what falls due, and laws about it (`README.md`, The world).

use super::expr::unsupported;
use super::machine::{Env, Halted, Machine};
use super::value::Value;
use crate::node::Expr;

impl<'l> Machine<'l> {
    /// `Engine` and `Liveness`.
    pub(super) fn kernel_node(&mut self, _env: &mut Env<'l>, e: &'l Expr) -> Halted<'l, Value<'l>> {
        Err(unsupported(e))
    }
}
