//! Tasks: steps that are each done once, whatever stops between them (card, Rules and effects).

use crate::error::{Halt, Halted};
use crate::eval::Env;
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_ir::{Branch, Expr};
use spec_lang_syntax::Span;

impl Interp<'_> {
    /// `all(a: f(x), b: g(y))`: every branch, in any order; the first failure is its own.
    pub(crate) fn all(&mut self, _env: &mut Env, _branches: &[Branch], span: Span) -> Halted<Value> {
        Err(Halt::unsupported(span, "`all`"))
    }

    /// `race(f(x), timeout(30s))`: the branch that is done first.
    pub(crate) fn race(
        &mut self,
        _env: &mut Env,
        _branches: &[Branch],
        _timeout: Option<&Expr>,
        span: Span,
    ) -> Halted<Value> {
        Err(Halt::unsupported(span, "`race`"))
    }
}
