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
        let mark = cx.mark();
        let cond = Box::new(self.lower_condition(cx, c)?);
        let then = self.lower_expr(cx, a);
        cx.pop_to(mark);
        Ok(ExprKind::If { cond, then: Box::new(then?), els: Box::new(self.lower_expr(cx, b)?) })
    }

    pub(super) fn lower_is(&mut self, cx: &mut Cx, recv: &ast::Expr, args: &[ast::Arg], span: Span) -> R<Expr> {
        let [arg] = args else {
            return Err(IrError::error("E-TYPE-ARITY", span, "`.is` takes one pattern"));
        };
        let value = Box::new(self.lower_expr(cx, recv)?);
        let mut binds = Vec::new();
        let pattern = self.lower_pattern(cx, &arg.value, &mut binds)?;
        Ok(Expr::new(ExprKind::Is { value, pattern: Box::new(pattern), binds }, span))
    }
}
