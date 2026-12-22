//! The opposite of what a test, a law or a claim asks for. A check that passes both ways asked for nothing: it never
//! came to that place, or its premise is never met.

use crate::walk::{self, Node};
use crate::{Mutant, Op};
use spec_lang_ir::{DeclRef, Program};
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{BinOp, Body, Decl, Expr, ExprKind, LambdaBody, StmtKind, Tail, Value};

/// The denials of `d`, in the order of its text.
pub fn denials(p: &Program, d: DeclRef) -> Vec<Mutant> {
    let Some(decl) = p.ast_of(d) else { return Vec::new() };
    let mut out = Vec::new();
    let mut put = |span: Span, text: String| out.push(Mutant { op: Op::Denial, decl: d, span, text });
    let mut deny = |e: &Expr| conclusions(e, &mut |e| put(e.span, format!("(not ({}))", p.snippet(e.span))));
    claims(decl, &mut deny);
    match (&decl.tail, d) {
        (Tail::Body(Body::Value(Value::Expr(law))), DeclRef::Law(_)) => deny(law),
        (Tail::Body(Body::Value(body)), DeclRef::Test(_)) => {
            let mut steps = Vec::new();
            walk::value(body, &mut |node| match node {
                Node::Stmt { stmt, .. } => match &stmt.kind {
                    StmtKind::Assert(e) => deny(e),
                    StmtKind::Expr(e) => {
                        if let ExprKind::Arrow(_, wanted) = &e.kind {
                            steps.push(wanted.span);
                        }
                    }
                    _ => {}
                },
                Node::Expr(_) => {}
            });
            // No rule gives a pair like this one, and none refuses with it.
            steps.into_iter().for_each(|wanted| put(wanted, "(\"nothing gives this\", 0)".into()));
        }
        _ => {}
    }
    out.sort_by_key(|m| (m.span.lo, m.span.hi));
    out
}

/// The value an example asks for, of the row or the step at `whole`: what somebody changes who wants green and not right.
pub fn wanted(p: &Program, d: DeclRef, whole: Span) -> Option<Span> {
    let decl = p.ast_of(d)?;
    let mut found = None;
    let mut look = |e: &Expr, span: Span| {
        if let (ExprKind::Arrow(_, wanted), true) = (&e.kind, span == whole) {
            found = Some(wanted.span);
        }
    };
    let tables = decl.notes.iter().filter(|n| n.path.dotted() == "cases");
    tables.flat_map(|n| n.args.iter().flatten()).for_each(|row| look(&row.value, row.value.span));
    if let Tail::Body(Body::Value(body)) = &decl.tail {
        walk::value(body, &mut |node| {
            if let Node::Stmt { stmt, .. } = node
                && let StmtKind::Expr(e) = &stmt.kind
            {
                look(e, stmt.span);
            }
        });
    }
    found
}

/// Every `T where claim` a declaration writes.
fn claims(decl: &Decl, deny: &mut dyn FnMut(&Expr)) {
    let params = decl.params.iter().flatten().filter_map(|q| q.ty.as_ref());
    params.chain(decl.result.iter().map(|r| &r.ty)).for_each(|ty| claim(ty, deny));
    if let (Tail::Body(Body::Value(Value::Expr(ty))), "type") = (&decl.tail, decl.kind.dotted().as_str()) {
        claim(ty, deny);
    }
}

fn claim(ty: &Expr, deny: &mut dyn FnMut(&Expr)) {
    match &ty.kind {
        ExprKind::Binary(BinOp::Where, of, said) => {
            claim(of, deny);
            deny(said);
        }
        ExprKind::Binary(_, a, b) => [a, b].into_iter().for_each(|t| claim(t, deny)),
        ExprKind::Index(_, args) | ExprKind::Group { args, .. } | ExprKind::Call(_, args) => {
            args.iter().for_each(|a| claim(&a.value, deny));
        }
        _ => {}
    }
}

/// What is asked for in the end: the right of `implies`, each side of `and`, what `all` asks of each.
fn conclusions(e: &Expr, see: &mut dyn FnMut(&Expr)) {
    match &e.kind {
        ExprKind::Binary(BinOp::Implies, _, then) => conclusions(then, see),
        ExprKind::Binary(BinOp::And, a, b) => [a, b].into_iter().for_each(|side| conclusions(side, see)),
        ExprKind::Cond(_, a, b) => [a, b].into_iter().for_each(|side| conclusions(side, see)),
        ExprKind::Group { args, trailing_comma: false } if args.len() == 1 && args[0].name.is_none() => {
            conclusions(&args[0].value, see);
        }
        ExprKind::Call(callee, args) if args.len() == 1 => match (&callee.kind, &args[0].value.kind) {
            (ExprKind::Field(_, m), ExprKind::Lambda(_, LambdaBody::Expr(each))) if m.name == "all" => {
                conclusions(each, see);
            }
            (ExprKind::Field(_, m), ExprKind::Lambda(..)) if m.name == "all" => see(e),
            (ExprKind::Field(_, m), _) if m.name == "all" => conclusions(&args[0].value, see),
            _ => see(e),
        },
        _ => see(e),
    }
}
