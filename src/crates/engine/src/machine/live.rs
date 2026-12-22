//! `eventually` and `within`: what a trace must still reach (`docs/idea/28-standard-library.md`).

use crate::error::{Halt, Halted};
use crate::eval::Env;
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_ir::Expr;
use spec_lang_syntax::Span;

impl Interp<'_> {
    /// Whether a world of the trace after `here`, no later than `within`, satisfies `pred`.
    pub(crate) fn liveness(
        &mut self,
        _env: &mut Env,
        _trace: &str,
        _here: Option<&str>,
        _within: Option<&Expr>,
        _pred: &Expr,
        span: Span,
    ) -> Halted<Value> {
        Err(Halt::unsupported(span, "`eventually` and `within`"))
    }
}
