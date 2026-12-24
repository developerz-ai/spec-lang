//! `a else b` of two Options where `a` can fail: `b` for the failure alone, or for a `none` too?

use crate::fails::Fails;
use spec_lang_diag::Diag;
use spec_lang_ir::visit::{exprs_of, walk_block, walk_expr};
use spec_lang_ir::{DeclRef, Expr, ExprKind, Program};
use spec_lang_types::{ElseKind, Typed};

pub(crate) fn check_either<'p>(p: &'p Program, typed: &Typed, fails: &Fails<'p>) -> Vec<Diag> {
    let mut out = Vec::new();
    for d in p.own() {
        let decl = p.qualified(p.info(d));
        let mut look = |e: &'p Expr| out.extend(open(p, typed, fails, e).map(|x| x.with_decl(decl.clone())));
        exprs_of(p, d).into_iter().for_each(|e| walk_expr(p, e, &mut look));
        if let DeclRef::Test(t) = d {
            walk_block(p, &p.test(t).body, &mut look);
        }
    }
    out
}

fn open<'p>(p: &Program, typed: &Typed, fails: &Fails<'p>, e: &'p Expr) -> Option<Diag> {
    let ExprKind::Else { value, fallback } = &e.kind else { return None };
    if typed.else_kind(e) != Some(ElseKind::FirstSome) || !fails.can(&fails.look(&[value])) {
        return None;
    }
    let (a, b) = (p.snippet(value.span), p.snippet(fallback.span));
    Some(
        Diag::error(
            "E-OPEN",
            e.span,
            "what stands before this `else` can fail and can be `none`: which of the two is meant?",
        )
        .with_note(format!("for a failure alone: `match try_call({a}) {{ Ok(x) => x; Err(_) => {b}; }}`"))
        .with_note(format!("for both: `match try_call({a}) {{ Ok(Some(x)) => Some(x); _ => {b}; }}`")),
    )
}
