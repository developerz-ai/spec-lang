//! `W-LINT-IDLE`: a part of a body that decides or changes nothing, though the program is taken: a condition that is
//! always so, the same question twice in a row of `else if`, a number that is always 0, a loop that never turns twice.
//! In a check the first two are `E-VACUOUS`. What a named constant holds is a switch, and `while true` a loop without end.

use spec_lang_diag::Diag;
use spec_lang_ir::visit::{exprs_of, walk_block, walk_expr, walk_stmts_in_block, walk_stmts_in_expr};
use spec_lang_ir::{BinOp, Block, DeclRef, Expr, ExprKind, Param, Program, Stmt, StmtKind};
use spec_lang_types::{Settles, Typed};

const CODE: &str = "W-LINT-IDLE";

pub(crate) fn slips(p: &Program, typed: &Typed, out: &mut Vec<Diag>) {
    for d in p.own() {
        let params: &[Param] = match d {
            DeclRef::Fn(f) => &p.func(f).params,
            DeclRef::Rule(r) => &p.rule(r).params,
            DeclRef::Law(l) => &p.law(l).params,
            DeclRef::Test(t) => &p.test(t).params,
            _ => &[],
        };
        let its = Settles { p, typed, params, this: None };
        let mut found = Vec::new();
        for e in exprs_of(p, d) {
            walk_expr(p, e, &mut |e| in_expr(&its, e, &mut found));
            walk_stmts_in_expr(p, e, &mut |s| in_stmt(&its, s, &mut found));
        }
        // A guard that is taken out, as a mistake is planted, leaves this behind.
        if let DeclRef::Rule(r) = d {
            let open = p.rule(r).guards.iter().filter(|g| matches!(g.cond.kind, ExprKind::Bool(true)));
            open.for_each(|g| settled(&its, &g.cond, &mut found));
        }
        if let DeclRef::Test(t) = d {
            walk_block(p, &p.test(t).body, &mut |e| in_expr(&its, e, &mut found));
            walk_stmts_in_block(p, &p.test(t).body, &mut |s| in_stmt(&its, s, &mut found));
        }
        if !found.is_empty() {
            let decl = p.qualified(p.info(d));
            out.extend(found.into_iter().map(|x| x.with_decl(decl.clone())));
        }
    }
}

fn in_expr<'p>(its: &Settles<'p>, e: &'p Expr, out: &mut Vec<Diag>) {
    match &e.kind {
        ExprKind::If { cond, els, .. } => {
            let mut rest = Vec::new();
            let mut at: &'p Expr = els;
            while let ExprKind::If { cond, els, .. } = &at.kind {
                rest.push(&**cond);
                at = els;
            }
            asked(its, cond, &rest, out);
        }
        ExprKind::Binary(BinOp::And | BinOp::Or, a, b) if its.are_one(a, b) => {
            let d = Diag::warning(CODE, e.span, "both sides are one, so the second asks nothing");
            out.push(d.with_edit(e.span, its.in_place_of(e.span, a)));
        }
        ExprKind::Binary(BinOp::Sub, a, b) if its.is_exact(a) && its.are_one(a, b) && its.ends(a) => {
            out.push(Diag::warning(CODE, e.span, "both sides are one, so this is always 0"));
        }
        ExprKind::Binary(BinOp::Mul, a, b) if a.span != b.span && its.is_exact(e) => {
            // What the other side does besides, a call may do.
            if is_zero(a) && its.ends(b) || is_zero(b) && its.ends(a) {
                out.push(Diag::warning(CODE, e.span, "one side is 0, so this is always 0"));
            }
        }
        _ => {}
    }
}

fn is_zero(e: &Expr) -> bool {
    matches!(e.kind, ExprKind::Int(0))
}

fn in_stmt<'p>(its: &Settles<'p>, s: &'p Stmt, out: &mut Vec<Diag>) {
    match &s.kind {
        StmtKind::If { cond, els, .. } => {
            let mut rest = Vec::new();
            let mut at = els.as_ref();
            while let Some(Block { stmts, .. }) = at
                && let [Stmt { kind: StmtKind::If { cond, els, .. }, .. }] = stmts.as_slice()
            {
                rest.push(cond);
                at = els.as_ref();
            }
            asked(its, cond, &rest, out);
        }
        StmtKind::While { cond, body } => {
            if !matches!(cond.kind, ExprKind::Bool(true)) {
                settled(its, cond, out);
            }
            if leaves(&body.stmts) {
                out.push(Diag::warning(CODE, s.span, "the first turn always leaves this loop: an `if` says so"));
            }
        }
        StmtKind::For { body, .. } if leaves(&body.stmts) => {
            out.push(Diag::warning(CODE, s.span, "the first turn always leaves this loop, so it looks at one item"));
        }
        _ => {}
    }
}

/// `cond`, and the questions of the `else if`s behind it.
fn asked<'p>(its: &Settles<'p>, cond: &'p Expr, rest: &[&'p Expr], out: &mut Vec<Diag>) {
    settled(its, cond, out);
    // A question that calls something may change what the next one is asked of.
    for again in rest.iter().take_while(|x| its.is_still(x)).filter(|x| its.are_one(cond, x)) {
        let what = "this is asked above already, so nothing comes here";
        out.push(Diag::warning(CODE, again.span, what).with_note("`else if` goes on where no question before it held"));
    }
}

fn settled<'p>(its: &Settles<'p>, cond: &'p Expr, out: &mut Vec<Diag>) {
    let Some(is) = its.holds(cond) else { return };
    let what = if is { "this always holds, so it decides nothing" } else { "this never holds, so nothing comes here" };
    out.push(its.because(Diag::warning(CODE, cond.span, what), cond, is));
}

/// Whether every way through the statements ends in a `return` or a `fail`.
fn leaves(stmts: &[Stmt]) -> bool {
    stmts.iter().any(|s| match &s.kind {
        StmtKind::Return(_) => true,
        StmtKind::Expr(e) => matches!(e.kind, ExprKind::Fail(_)),
        StmtKind::If { then, els: Some(els), .. } => leaves(&then.stmts) && leaves(&els.stmts),
        StmtKind::Match { arms, .. } => !arms.is_empty() && arms.iter().all(|a| leaves(&a.body.stmts)),
        _ => false,
    })
}
