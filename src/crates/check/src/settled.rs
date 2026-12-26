//! Warnings that the types of a program settle: an `else` behind what cannot fail, and an error in `@fails` that the
//! body cannot give.

use crate::fails::Fails;
use spec_lang_diag::Diag;
use spec_lang_ir::visit::{exprs_of, walk_block, walk_expr};
use spec_lang_ir::{DeclRef, Expr, ExprKind, Program};
use spec_lang_syntax::Span;
use spec_lang_types::{ElseKind, Typed};

pub(crate) fn settled(p: &Program, typed: &Typed, out: &mut Vec<Diag>) {
    let fails = Fails::of(p, typed);
    for d in p.own() {
        let decl = p.qualified(p.info(d));
        let mut found = |x: Option<Diag>| out.extend(x.map(|x| x.with_decl(decl.clone())));
        for e in exprs_of(p, d) {
            walk_expr(p, e, &mut |e| found(dead_else(p, typed, &fails, e)));
        }
        if let DeclRef::Test(t) = d {
            walk_block(p, &p.test(t).body, &mut |e| found(dead_else(p, typed, &fails, e)));
        }
    }
    out.extend(fails.unused());
}

fn dead_else<'p>(p: &Program, typed: &Typed, fails: &Fails<'p>, e: &'p Expr) -> Option<Diag> {
    let ExprKind::Else { value, .. } = &e.kind else { return None };
    if typed.else_kind(e) != Some(ElseKind::Handle) || fails.can(&fails.look(&[value])) {
        return None;
    }
    let rest = Span { lo: value.span.hi, ..e.span };
    Some(
        Diag::warning("W-LINT-DEAD-ELSE", rest, "what stands before this `else` cannot fail, so it is never taken")
            .with_edit(e.span, p.snippet(value.span)),
    )
}
