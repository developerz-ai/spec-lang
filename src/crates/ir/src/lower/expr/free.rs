//! The core library's free names, and the calls of the world: `placed.emit(..)`.

use crate::error::IrError;
use crate::expr::{Expr, ExprKind};
use crate::ids::DeclRef;
use crate::lower::Lowerer;
use crate::lower::cx::{Cx, Local, R};
use crate::lower::scope::Binding;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, ExprKind as AK};

/// The core free names that no file of core declares (`docs/idea/28-standard-library.md`, How to read 3). None is reserved:
/// what a program calls so goes before it, and so does a parameter in its body (card, Expressions).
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

    /// `old(e)`: what `e` is before the body.
    pub(super) fn lower_old(&mut self, cx: &mut Cx, args: &[ast::Arg], span: Span) -> R<Expr> {
        let Some(before) = cx.before.take() else {
            let what = "`old(..)` stands in a `@post`, and not in another `old(..)`";
            return Err(IrError::error("E-NAME-UNKNOWN", span, what));
        };
        let behind = cx.locals.split_off(before);
        let from = self.told();
        let value = match args {
            [ast::Arg { name: None, value, .. }] => self.lower_expr(cx, value),
            _ => Err(IrError::error("E-TYPE-ARITY", span, "`old` takes one value")),
        };
        let value = self.worded(from, value, |lw, e| {
            let is_behind = |l: &Local| e.span.is_some_and(|at| lw.prog.snippet(at) == l.name);
            if e.code != "E-NAME-UNKNOWN" || !behind.iter().any(is_behind) {
                return e;
            }
            e.with_note(
                "`old(..)` is read before the body: there is no `result` yet, and nothing that the condition binds",
            )
        });
        cx.locals.extend(behind);
        cx.before = Some(before);
        Ok(Expr::new(ExprKind::Old(Box::new(value?)), span))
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
        match self.binding_of(cx, of) {
            Some(Ok(Binding::Decl(DeclRef::Event(e)))) => self.lower_emit(cx, e, op, args, span).map(Some),
            // `count.one(..)` is a part of a use that is a rule itself, and a call like any other.
            Some(Ok(Binding::Decl(DeclRef::Rule(_)))) if matches!(self.binding_of(cx, callee), Some(Ok(_))) => Ok(None),
            Some(Ok(Binding::Decl(DeclRef::Rule(r)))) => self.lower_start(cx, r, op, args, span).map(Some),
            _ => Ok(None),
        }
    }
}
