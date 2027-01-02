//! `E-VACUOUS` for a check that checks nothing: its condition is so whatever the values are, so it is green for a program
//! that is wrong, too. One that no value meets is told where nobody would hear of it from a run: a `@pre` and a `@guard`
//! that let nobody in, and the left of an `implies`. A law or an `assert` that is always false says so itself.

use crate::dropped::Acts;
use spec_lang_diag::Diag;
use spec_lang_ir::visit::{exprs_of, walk_stmts_in_block, walk_stmts_in_expr};
use spec_lang_ir::{BinOp, DeclRef, Expr, ExprKind, Param, Stmt, StmtKind};
use spec_lang_types::Settles;

pub(crate) fn check_idle(acts: &Acts<'_>) -> Vec<Diag> {
    let p = acts.p;
    let mut out = Vec::new();
    for d in p.own() {
        let first = out.len();
        let params: &[Param] = match d {
            DeclRef::Fn(f) => &p.func(f).params,
            DeclRef::Rule(r) => &p.rule(r).params,
            DeclRef::Law(l) => &p.law(l).params,
            DeclRef::Test(t) => &p.test(t).params,
            _ => &[],
        };
        let its = Settles { p, typed: acts.typed, params, this: None };
        match d {
            DeclRef::Fn(f) => {
                let f = p.func(f);
                out.extend(f.access.iter().filter_map(|g| access(&its, &g.cond)));
                out.extend(f.pre.iter().filter_map(|c| gate(&its, &c.cond)));
                out.extend(f.post.iter().filter_map(|c| claim(&its, &c.cond)));
            }
            DeclRef::Rule(r) => {
                let r = p.rule(r);
                out.extend(r.access.iter().filter_map(|g| access(&its, &g.cond)));
                out.extend(r.pre.iter().filter_map(|c| gate(&its, &c.cond)));
                // `true` is nobody's slip: `W-LINT-IDLE`.
                let guards = r.guards.iter().filter(|g| !matches!(g.cond.kind, ExprKind::Bool(true)));
                out.extend(guards.filter_map(|g| gate(&its, &g.cond)));
                out.extend(r.post.iter().filter_map(|c| claim(&its, &c.cond)));
            }
            DeclRef::Law(l) => out.extend(claim(&its, &p.law(l).body)),
            _ => {}
        }
        let mut asserts = |s| out.extend(assert(&its, s));
        exprs_of(p, d).into_iter().for_each(|e| walk_stmts_in_expr(p, e, &mut asserts));
        if let DeclRef::Test(t) = d {
            walk_stmts_in_block(p, &p.test(t).body, &mut asserts);
        }
        if out.len() > first {
            let decl = p.qualified(p.info(d));
            out[first..].iter_mut().for_each(|x| x.decl = Some(decl.clone()));
        }
    }
    for c in p.claims.iter().filter(|c| c.module.index() > 0) {
        let its = Settles { p, typed: acts.typed, params: &[], this: Some(&c.self_ty) };
        out.extend(match its.holds(&c.expr) {
            Some(true) => Some(told(&its, &c.expr, "this holds of every value, so the type refuses none", true)),
            // A type without a value is `E-CLAIM`.
            Some(false) => None,
            None => twice(&its, &c.expr),
        });
    }
    out
}

/// `@access(true)` says that anybody may.
fn access<'p>(its: &Settles<'p>, e: &'p Expr) -> Option<Diag> {
    if matches!(e.kind, ExprKind::Bool(_)) { None } else { gate(its, e) }
}

fn assert<'p>(its: &Settles<'p>, s: &'p Stmt) -> Option<Diag> {
    if let StmtKind::Assert(e) = &s.kind { claim(its, e) } else { None }
}

/// What a law, a `@post` or an `assert` says.
fn claim<'p>(its: &Settles<'p>, e: &'p Expr) -> Option<Diag> {
    if let ExprKind::Binary(BinOp::Implies, left, _) = &e.kind
        && let Some(is) = its.holds(left)
    {
        let what = if is {
            "the left of `implies` always holds, so it asks nothing"
        } else {
            "the left of `implies` never holds, so nothing is asked of the right"
        };
        return Some(told(its, left, what, is));
    }
    if its.holds(e) == Some(true) {
        return Some(told(its, e, "this holds whatever the values are, so it checks nothing", true));
    }
    twice(its, e)
}

/// What lets a call in or not.
fn gate<'p>(its: &Settles<'p>, e: &'p Expr) -> Option<Diag> {
    match its.holds(e) {
        Some(true) => Some(told(its, e, "this always holds, so it refuses nobody", true)),
        Some(false) => Some(told(its, e, "this never holds, so it refuses everybody", false)),
        None => twice(its, e),
    }
}

/// `b and b`.
fn twice<'p>(its: &Settles<'p>, e: &'p Expr) -> Option<Diag> {
    let one = its.one_of(e)?;
    let d = Diag::error("E-VACUOUS", e.span, "both sides are one, so the second asks nothing");
    Some(d.with_edit(e.span, its.p.snippet(one.span)))
}

fn told<'p>(its: &Settles<'p>, e: &'p Expr, what: &str, is: bool) -> Diag {
    let (at, _) = its.cause(e, is);
    its.because(Diag::error("E-VACUOUS", at.span, what), e, is)
}
