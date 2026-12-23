//! The core library's free names, and the calls of the world: `placed.emit(..)`.

use crate::error::IrError;
use crate::expr::{Expr, ExprKind};
use crate::ids::DeclRef;
use crate::lower::Lowerer;
use crate::lower::cx::{Cx, R};
use crate::lower::names::{Core, Named};
use crate::lower::scope::Binding;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, ExprKind as AK};

/// The core free names (`docs/idea/28-standard-library.md`, How to read 3).
/// Not reserved: a parameter may take one, and then its body cannot call
/// the free one (card, Expressions).
pub(crate) const FREE_NAMES: &[&str] = &["try_call", "all", "race", "timeout", "old"];

impl Lowerer {
    /// `try_call(f(x))`: what the call gives, or its failure.
    pub(super) fn lower_try_call(&mut self, cx: &mut Cx, args: &[ast::Arg], span: Span) -> R<Expr> {
        let [arg] = args else {
            return Err(IrError::error("E-TYPE-ARITY", span, "`try_call` takes one call"));
        };
        let call = self.lower_expr(cx, &arg.value)?;
        if !matches!(call.kind, ExprKind::Call { .. }) {
            return Err(IrError::error(
                "E-TYPE-MISMATCH",
                arg.span,
                "`try_call` takes a call, whose failure it catches",
            )
            .with_expected("a call: `f(x)`", self.prog.snippet(arg.span)));
        }
        Ok(Expr::new(ExprKind::TryCall(Box::new(call)), span))
    }

    /// What `callee(args)` is when it asks something of the world; `None` for any other call.
    pub(super) fn world_call(
        &mut self,
        cx: &mut Cx,
        callee: &ast::Expr,
        args: &[ast::Arg],
        span: Span,
    ) -> R<Option<Expr>> {
        let AK::Field(of, op) = &callee.kind else { return Ok(None) };
        if let AK::Name(n) = &of.kind
            && let Ok(Named::Core(Core::Id)) = self.resolve(cx, n, of.span)
        {
            return Err(IrError::unsupported(
                span,
                format!("`Id.{}(..)`: no program asks the world for an id", op.name),
            ));
        }
        match self.binding_of(cx, of) {
            Some(Ok(Binding::Decl(DeclRef::Event(e)))) => self.lower_emit(cx, e, op, args, span).map(Some),
            Some(Ok(Binding::Decl(DeclRef::Rule(r)))) => self.lower_start(cx, r, op, args, span).map(Some),
            _ => Ok(None),
        }
    }
}
