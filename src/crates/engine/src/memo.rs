//! `@memo(n)`: a call of a `fn` whose arguments came before gets the result it had (card, Budgets).

use crate::error::{Halt, Halted};
use crate::eval::Env;
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_ir::FnDecl;

impl<'p> Interp<'p> {
    /// The result of this call of `d` if it is kept, else what `run` gives, kept when it is no failure.
    pub(crate) fn cached(
        &mut self,
        env: &mut Env,
        d: &'p FnDecl,
        run: impl FnOnce(&mut Self, &mut Env) -> Halted<Value>,
    ) -> Halted<Value> {
        match &d.memo {
            None => run(self, env),
            Some(m) => Err(Halt::unsupported(m.span, "`@memo`")),
        }
    }
}
