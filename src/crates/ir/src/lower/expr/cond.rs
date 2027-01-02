//! Expressions that test a value: comparisons, `else`, `if`, `.is(pattern)`.

use crate::error::IrError;
use crate::expr::*;
use crate::lower::Lowerer;
use crate::lower::cx::{Cx, R};
use crate::lower::pattern::sides_of;
use spec_lang_diag::Edit;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, BinOp as AB, ExprKind as AK};

impl Lowerer {
    pub(super) fn lower_compare(&mut self, cx: &mut Cx, first: &ast::Expr, rest: &[(CmpOp, ast::Expr)]) -> R<ExprKind> {
        self.one_way(first, rest)?;
        let first = Box::new(self.lower_expr(cx, first)?);
        let mut out = Vec::new();
        for (op, x) in rest {
            out.push((*op, self.lower_expr(cx, x)?));
        }
        Ok(ExprKind::Compare(first, out))
    }

    /// `a <= b < c` reads as one order. A chain with `!=`, with `in` or of both directions says less than it seems:
    /// `a != b != c` holds where `a == c`.
    fn one_way(&self, first: &ast::Expr, rest: &[(CmpOp, ast::Expr)]) -> R<()> {
        let all = |ops: [CmpOp; 3]| rest.iter().all(|(op, _)| ops.contains(op));
        let is_order = all([CmpOp::Eq, CmpOp::Lt, CmpOp::Le]) || all([CmpOp::Eq, CmpOp::Gt, CmpOp::Ge]);
        let Some((_, last)) = rest.last().filter(|_| rest.len() > 1 && !is_order) else { return Ok(()) };
        let operands: Vec<&ast::Expr> = std::iter::once(first).chain(rest.iter().map(|(_, x)| x)).collect();
        let pair = |a: usize, op: CmpOp, b: usize| {
            let text = |i: usize| operands.get(i).map_or("", |x| self.prog.snippet(x.span));
            format!("{} {} {}", text(a), op.text(), text(b))
        };
        let pairs: Vec<String> = if rest.iter().all(|(op, _)| *op == CmpOp::Ne) {
            let all = (1..operands.len()).flat_map(|b| (0..b).map(move |a| (a, b)));
            all.map(|(a, b)| pair(a, CmpOp::Ne, b)).collect()
        } else {
            rest.iter().enumerate().map(|(i, (op, _))| pair(i, *op, i + 1)).collect()
        };
        let span = first.span.to(last.span);
        Err(IrError::error("E-OPEN", span, "a chain of comparisons goes one way: `==` with `<` `<=`, or with `>` `>=`")
            .with_edit(span, format!("({})", pairs.join(" and "))))
    }

    /// `seen[w] else 0 + 1`: the count or 1, or the count or 0 with 1 more. The grammar reads the first, and whoever
    /// writes it may mean either.
    fn one_reading(&self, v: &ast::Expr, f: &ast::Expr) -> R<()> {
        let mut first = f;
        while let AK::Binary(op, l, _) = &first.kind
            && !matches!(op, AB::RangeIncl | AB::RangeExcl | AB::Where | AB::Bar)
        {
            first = l;
        }
        if let AK::Compare(l, _) = &first.kind {
            first = l;
            while let AK::Binary(_, l, _) = &first.kind {
                first = l;
            }
        }
        if first.span == f.span {
            return Ok(());
        }
        let text = |span| self.prog.snippet(span);
        let edit = |span: Span, text: String| vec![Edit { span, text }];
        Err(IrError::error("E-OPEN", f.span, "an operator behind `else` can be read in two ways")
            .with_alternative(
                "the operator belongs to the value behind `else`",
                edit(f.span, format!("({})", text(f.span))),
            )
            .with_alternative(
                "it takes what the `else` gives",
                edit(v.span.to(first.span), format!("({})", text(v.span.to(first.span)))),
            ))
    }

    pub(super) fn lower_else(&mut self, cx: &mut Cx, v: &ast::Expr, f: &ast::Expr) -> R<ExprKind> {
        self.one_reading(v, f)?;
        Ok(ExprKind::Else { value: Box::new(self.lower_expr(cx, v)?), fallback: Box::new(self.lower_expr(cx, f)?) })
    }

    pub(super) fn lower_cond(&mut self, cx: &mut Cx, c: &ast::Expr, a: &ast::Expr, b: &ast::Expr) -> R<ExprKind> {
        let mark = cx.mark();
        let cond = Box::new(self.lower_condition(cx, c)?);
        let then = self.lower_expr(cx, a);
        cx.pop_to(mark);
        Ok(ExprKind::If { cond, then: Box::new(then?), els: Box::new(self.lower_expr(cx, b)?) })
    }

    /// `n.is(0 | 1)`: a `match` with an arm for each side.
    fn lower_is_one_of(&mut self, cx: &mut Cx, scrutinee: Box<Expr>, sides: &[ast::Expr], span: Span) -> R<Expr> {
        let mut arms = Vec::new();
        for side in sides {
            let mark = cx.mark();
            let mut binds = Vec::new();
            let pattern = self.lower_pattern(cx, side, &mut binds);
            cx.pop_to(mark);
            let pattern = pattern?;
            if let Some(name) = binds.first() {
                let what = format!("`.is` with `|` only asks, so it cannot give `{name}`: write `_`");
                return Err(IrError::error("E-NAME-KIND", side.span, what)
                    .with_note("a `match` has an arm for each, with its names"));
            }
            arms.push(Arm { pattern, value: Expr::new(ExprKind::Bool(true), side.span), of: 0, span: side.span });
        }
        if scrutinee.is_wrong() {
            return Ok(*scrutinee);
        }
        let value = Expr::new(ExprKind::Bool(false), span);
        arms.push(Arm { pattern: Pattern::Wild, value, of: 1, span });
        Ok(Expr::new(ExprKind::Match { scrutinee, arms }, span))
    }

    pub(super) fn lower_is(&mut self, cx: &mut Cx, recv: &ast::Expr, args: &[ast::Arg], span: Span) -> R<Expr> {
        let [arg] = args else {
            return Err(IrError::error("E-TYPE-ARITY", span, "`.is` takes one pattern"));
        };
        let value = Box::new(self.lower_expr(cx, recv)?);
        let sides = sides_of(&arg.value)?;
        if sides.len() > 1 {
            return self.lower_is_one_of(cx, value, &sides, span);
        }
        let mut binds = Vec::new();
        cx.asks = Some(Vec::new());
        let pattern = self.lower_pattern(cx, &arg.value, &mut binds);
        let computed = cx.asks.take().unwrap_or_default();
        if let Some(d) = self.computed_in(cx, span, computed) {
            self.part(pattern.map(|_| ()))?;
            return Err(d);
        }
        let pattern = pattern?;
        Ok(Expr::new(ExprKind::Is { value, pattern: Box::new(pattern), binds }, span))
    }
}
