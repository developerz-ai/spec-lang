//! Every expression of a tree, each before what it is made of. A type and a pattern are expressions too. What a text
//! has between braces is left to the caller, who has the source.

use spec_lang_syntax::ast::{Arg, Block, Body, Decl, Else, Expr, ExprKind, IfStmt, LambdaBody, Match, Note, Param};
use spec_lang_syntax::ast::{Stmt, StmtKind, Tail, Value};

type Found<'a, 't> = &'a mut dyn FnMut(&'t Expr);

/// Those of a declaration: its notes, parameters, result and body, not its children.
pub(super) fn decl<'t>(d: &'t Decl, found: Found<'_, 't>) {
    notes(&d.notes, found);
    params(d.params.as_deref().unwrap_or(&[]), found);
    d.result.iter().for_each(|r| expr(&r.ty, found));
    if let Tail::Body(Body::Value(v)) = &d.tail {
        value(v, found);
    }
}

pub(super) fn value<'t>(v: &'t Value, found: Found<'_, 't>) {
    match v {
        Value::Expr(e) => expr(e, found),
        Value::Block(b) => block(b, found),
        Value::Match(m) => arms(m, found),
    }
}

fn notes<'t>(notes: &'t [Note], found: Found<'_, 't>) {
    notes.iter().filter_map(|n| n.args.as_deref()).for_each(|a| args(a, found));
}

fn params<'t>(params: &'t [Param], found: Found<'_, 't>) {
    for p in params {
        notes(&p.notes, found);
        p.ty.iter().chain(&p.default).for_each(|e| expr(e, found));
    }
}

fn block<'t>(b: &'t Block, found: Found<'_, 't>) {
    b.stmts.iter().for_each(|s| stmt(s, found));
}

fn arms<'t>(m: &'t Match, found: Found<'_, 't>) {
    expr(&m.scrutinee, found);
    for a in &m.arms {
        expr(&a.pattern, found);
        value(&a.value, found);
    }
}

fn stmt<'t>(s: &'t Stmt, found: Found<'_, 't>) {
    match &s.kind {
        StmtKind::Let { ty, value: v, .. } => {
            ty.iter().for_each(|t| expr(t, found));
            value(v, found);
        }
        StmtKind::Return(v) => v.iter().for_each(|v| value(v, found)),
        StmtKind::Assert(e) | StmtKind::Expr(e) => expr(e, found),
        StmtKind::Assign { place, value: v } => {
            expr(place, found);
            value(v, found);
        }
        StmtKind::For { iter, body, .. } => {
            expr(iter, found);
            block(body, found);
        }
        StmtKind::While { cond, body } => {
            expr(cond, found);
            block(body, found);
        }
        StmtKind::If(i) => branch(i, found),
        StmtKind::Match(m) => arms(m, found),
    }
}

fn branch<'t>(i: &'t IfStmt, found: Found<'_, 't>) {
    expr(&i.cond, found);
    block(&i.then, found);
    match &i.els {
        Some(Else::If(next)) => branch(next, found),
        Some(Else::Block(b)) => block(b, found),
        None => {}
    }
}

fn args<'t>(args: &'t [Arg], found: Found<'_, 't>) {
    args.iter().for_each(|a| expr(&a.value, found));
}

pub(super) fn expr<'t>(e: &'t Expr, found: Found<'_, 't>) {
    found(e);
    match &e.kind {
        ExprKind::Name(_) | ExprKind::Num(_) | ExprKind::Bool(_) | ExprKind::Text(_) | ExprKind::Hole(_) => {}
        ExprKind::Group { args: items, .. } | ExprKind::List(items) => args(items, found),
        ExprKind::Field(x, _) | ExprKind::Unary(_, x) | ExprKind::Sup(x, _) | ExprKind::Fail(x) => expr(x, found),
        ExprKind::Call(x, items) | ExprKind::Index(x, items) => {
            expr(x, found);
            args(items, found);
        }
        ExprKind::Binary(_, l, r) | ExprKind::Arrow(l, r) | ExprKind::Else(l, r) => {
            expr(l, found);
            expr(r, found);
        }
        ExprKind::Compare(first, rest) => {
            expr(first, found);
            rest.iter().for_each(|(_, x)| expr(x, found));
        }
        // Its parameters are a pattern, which binds and means nothing else.
        ExprKind::Lambda(_, LambdaBody::Expr(x)) => expr(x, found),
        ExprKind::Lambda(_, LambdaBody::Block(b)) => block(b, found),
        ExprKind::Cond(c, a, b) => [c, a, b].into_iter().for_each(|x| expr(x, found)),
    }
}
