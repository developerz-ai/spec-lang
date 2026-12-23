//! Which declarations are typed first: one whose result nobody wrote, after those of its kind that it needs.

use spec_lang_ir::visit::{walk_expr, walk_stmts_in_expr};
use spec_lang_ir::{Callee, DeclRef, Expr, ExprKind, Program, StmtKind};
use std::collections::BTreeSet;

/// Every declaration once: those without a written result, each behind what it needs, then the others as they stand.
/// Of two that need each other one is first.
pub(super) fn order(p: &Program) -> Vec<DeclRef> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for d in declared(p) {
        let mut open = Vec::new();
        let mut next = Some(d).filter(|d| body(p, *d).is_some() && seen.insert(*d));
        // Without recursion: a chain of calls is as long as the program.
        while let Some(d) = next.take() {
            open.push((d, needs(p, d)));
            while let Some((d, needs)) = open.last_mut() {
                next = std::iter::from_fn(|| needs.pop()).find(|d| seen.insert(*d));
                if next.is_some() {
                    break;
                }
                out.push(*d);
                open.pop();
            }
        }
    }
    out.extend(declared(p).filter(|d| !seen.contains(d)));
    out
}

/// What the program and its libraries declare, and what the words of a library are made of. The toolchain performs core,
/// but for the functions that say when a timer is due.
fn declared(p: &Program) -> impl Iterator<Item = DeclRef> {
    let timers = p.timers().into_iter().map(|(_, _, t)| DeclRef::Fn(t.next)).filter(|d| p.is_core(p.info(*d)));
    let words = p.modules.iter().skip(1).flat_map(|m| m.words.decls.iter().copied());
    p.own().chain(words).chain(timers.collect::<BTreeSet<_>>())
}

/// The body that gives the result of `d`, when no type is written for it.
fn body(p: &Program, d: DeclRef) -> Option<&Expr> {
    match d {
        DeclRef::Const(c) if p.constant(c).ty.is_none() => Some(&p.constant(c).value),
        DeclRef::Fn(f) if p.func(f).result.is_none() => p.func(f).body.expr(),
        DeclRef::Rule(r) if p.rule(r).result.is_none() => p.rule(r).body.expr(),
        _ => None,
    }
}

/// The declarations without a written result that the body of `d` names, the first last. Whose member `x.f` is nobody knows
/// yet: it is each of that name.
fn needs(p: &Program, d: DeclRef) -> Vec<DeclRef> {
    let mut out = Vec::new();
    if let Some(e) = body(p, d) {
        walk_expr(p, e, &mut |x| {
            out.extend(match x.kind {
                ExprKind::Const(c) => Some(DeclRef::Const(c)),
                ExprKind::Call { callee: Callee::Fn(f), .. } => Some(DeclRef::Fn(f)),
                ExprKind::Call { callee: Callee::Rule(r), .. } => Some(DeclRef::Rule(r)),
                _ => None,
            });
            if let ExprKind::Method { name, .. } = &x.kind {
                out.extend(p.members_named(name));
            }
        });
        walk_stmts_in_expr(p, e, &mut |s| {
            if let StmtKind::MemberCall { name, .. } = &s.kind {
                out.extend(p.members_named(name));
            }
        });
    }
    out.retain(|d| body(p, *d).is_some());
    out.reverse();
    out
}
