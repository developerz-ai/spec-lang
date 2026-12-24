//! Warnings that the types of a program settle: an `else` behind what cannot fail, a guard that refuses nobody or
//! everybody, and an error in `@fails` that the body cannot give.

use crate::fails::Fails;
use spec_lang_diag::Diag;
use spec_lang_ir::shape::open;
use spec_lang_ir::visit::{exprs_of, walk_block, walk_expr};
use spec_lang_ir::{BinOp, CmpOp, DeclRef, Expr, ExprKind, Guard, Param, Program, Ty, TypeDef, UnOp};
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
        match d {
            DeclRef::Test(t) => walk_block(p, &p.test(t).body, &mut |e| found(dead_else(p, typed, &fails, e))),
            DeclRef::Rule(r) => {
                let r = p.rule(r);
                r.guards.iter().for_each(|g| found(dead_guard(p, &r.params, g)));
            }
            _ => {}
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

fn dead_guard(p: &Program, params: &[Param], g: &Guard) -> Option<Diag> {
    let what = match holds(p, params, &g.cond)? {
        true => "the types say this already, so the guard refuses nobody",
        false => "the types say that this never holds, so the guard refuses everybody",
    };
    Some(Diag::warning("W-LINT-DEAD-GUARD", g.span, what))
}

/// Whether `e` holds, where the types of what it compares settle that.
fn holds(p: &Program, params: &[Param], e: &Expr) -> Option<bool> {
    let holds = |e: &Expr| holds(p, params, e);
    match &e.kind {
        ExprKind::Bool(b) => Some(*b),
        ExprKind::Unary(UnOp::Not, x) => holds(x).map(|b| !b),
        ExprKind::Binary(op @ (BinOp::And | BinOp::Or), a, b) => {
            let ends = *op == BinOp::Or;
            match (holds(a), holds(b)) {
                (Some(x), _) | (_, Some(x)) if x == ends => Some(ends),
                (Some(_), Some(_)) => Some(!ends),
                _ => None,
            }
        }
        ExprKind::Compare(first, rest) => {
            let mut left = &**first;
            let mut all = Some(true);
            for (op, right) in rest {
                match compare(*op, bounds(p, params, left)?, bounds(p, params, right)?) {
                    Some(false) => return Some(false),
                    Some(true) => {}
                    None => all = None,
                }
                left = right;
            }
            all
        }
        _ => None,
    }
}

/// The least and the greatest number something can be.
type Bounds = (i128, i128);

fn compare(op: CmpOp, a: Bounds, b: Bounds) -> Option<bool> {
    let less = |a: Bounds, b: Bounds, or_equal: bool| {
        let always = if or_equal { a.1 <= b.0 } else { a.1 < b.0 };
        let never = if or_equal { a.0 > b.1 } else { a.0 >= b.1 };
        if always { Some(true) } else { never.then_some(false) }
    };
    let equal = if a.1 < b.0 || b.1 < a.0 { Some(false) } else { (a.0 == a.1 && a == b).then_some(true) };
    match op {
        CmpOp::Lt => less(a, b, false),
        CmpOp::Le => less(a, b, true),
        CmpOp::Gt => less(b, a, false),
        CmpOp::Ge => less(b, a, true),
        CmpOp::Eq => equal,
        CmpOp::Ne => equal.map(|e| !e),
        CmpOp::In => None,
    }
}

/// What a number, a constant, a parameter, a state or a field of one can be by its written type.
fn bounds(p: &Program, params: &[Param], e: &Expr) -> Option<Bounds> {
    match &e.kind {
        ExprKind::Int(n) => Some((*n, *n)),
        ExprKind::Const(c) => bounds(p, params, &p.constant(*c).value),
        _ => match &*open(p, written(p, params, e)?).0 {
            Ty::Range(r) if r.base == Ty::Int => {
                r.whole().ok().map(|(lo, hi)| (lo, if r.inclusive { hi } else { hi - 1 }))
            }
            _ => None,
        },
    }
}

fn written<'p>(p: &'p Program, params: &'p [Param], e: &Expr) -> Option<&'p Ty> {
    match &e.kind {
        ExprKind::Local(name) => params.iter().find(|x| x.name == *name).map(|x| &x.ty),
        ExprKind::State(s) => Some(&p.state(*s).ty),
        ExprKind::Prop { recv, name, .. } => {
            let Ty::Named(t, _) = *open(p, written(p, params, recv)?).0 else { return None };
            let TypeDef::Record(fields) = &p.ty(t).def else { return None };
            fields.iter().find(|f| f.name == *name).map(|f| &f.ty)
        }
        _ => None,
    }
}
