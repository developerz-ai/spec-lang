//! What only a `machine` body may say (card, Machine altitude).

use super::Env;
use crate::error::{Halt, Halted};
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_ir::Expr;

impl Interp<'_> {
    /// `machine { }`: the block, with places in place of values.
    pub(crate) fn machine_body(&mut self, _env: &mut Env, body: &Expr) -> Halted<Value> {
        Err(Halt::unsupported(body.span, "a `machine` body"))
    }
}
