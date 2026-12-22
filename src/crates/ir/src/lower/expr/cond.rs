//! Expressions that test a value: comparisons, `else`, `if`, `.is(pattern)`.

use crate::error::IrError;
use crate::expr::*;
use crate::lower::Lowerer;
use crate::lower::cx::{Cx, R};
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, ExprKind as AK};

impl Lowerer {
    pub(super) fn lower_compare(&mut self, cx: &mut Cx, first: &ast::Expr, rest: &[(CmpOp, ast::Expr)]) -> R<ExprKind> {
        let first = Box::new(self.lower_expr(cx, first)?);
        let mut out = Vec::new();
        for (op, x) in rest {
            out.push((*op, self.lower_expr(cx, x)?));
        }
        Ok(ExprKind::Compare(first, out))
    }

    pub(super) fn lower_else(&mut self, cx: &mut Cx, v: &ast::Expr, f: &ast::Expr) -> R<ExprKind> {
        Ok(ExprKind::Else {
            unwrap_option: !matches!(v.kind, AK::Index(..)),
            value: Box::new(self.lower_expr(cx, v)?),
            fallback: Box::new(self.lower_expr(cx, f)?),
        })
    }

    pub(super) fn lower_cond(&mut self, cx: &mut Cx, c: &ast::Expr, a: &ast::Expr, b: &ast::Expr) -> R<ExprKind> {
        Ok(ExprKind::If {
            cond: Box::new(self.lower_expr(cx, c)?),
            then: Box::new(self.lower_expr(cx, a)?),
            els: Box::new(self.lower_expr(cx, b)?),
        })
    }

    pub(super) fn lower_is(&mut self, cx: &mut Cx, recv: &ast::Expr, args: &[ast::Arg], span: Span) -> R<Expr> {
        let [arg] = args else {
            return Err(IrError::error("E-TYPE-ARITY", span, "`.is` takes one pattern"));
        };
        let value = Box::new(self.lower_expr(cx, recv)?);
        let mark = cx.mark();
        let mut binds = Vec::new();
        let pattern = self.lower_pattern(cx, &arg.value, &mut binds)?;
        cx.pop_to(mark);
        if !binds.is_empty() {
            return Err(IrError::unsupported(arg.span, "a pattern in `.is(...)` that binds names"));
        }
        Ok(Expr::new(ExprKind::Is { value, pattern: Box::new(pattern), binds }, span))
    }
}
