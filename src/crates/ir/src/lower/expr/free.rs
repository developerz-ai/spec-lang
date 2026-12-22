//! The core library's free names, and the calls of the world: `placed.emit(..)`.

use crate::expr::Expr;
use crate::ids::DeclRef;
use crate::lower::Lowerer;
use crate::lower::cx::{Cx, R};
use crate::lower::scope::Binding;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, ExprKind as AK};

/// The core free names (`docs/idea/28-standard-library.md`, How to read 3).
/// Not reserved: a parameter may take one, and then its body cannot call
/// the free one (card, Expressions).
pub(crate) const FREE_NAMES: &[&str] = &["now", "try_call", "all", "race", "timeout", "old"];

impl Lowerer {
    /// What `callee(args)` is when it asks something of the world; `None` for any other call.
    pub(super) fn world_call(
        &mut self,
        cx: &mut Cx,
        callee: &ast::Expr,
        args: &[ast::Arg],
        span: Span,
    ) -> R<Option<Expr>> {
        let AK::Field(of, op) = &callee.kind else { return Ok(None) };
        match self.binding_of(cx, of) {
            Some(Ok(Binding::Decl(DeclRef::Event(e)))) => self.lower_emit(cx, e, op, args, span).map(Some),
            _ => Ok(None),
        }
    }
}
