//! Every expression and statement of a body, in the order they are written, but for what is no value: patterns, types.

use spec_lang_syntax::ast::{Arg, Block, Else, Expr, ExprKind, IfStmt, LambdaBody, Match, Stmt, StmtKind, Value};

pub(crate) enum Node<'a> {
    Expr(&'a Expr),
    Stmt {
        stmt: &'a Stmt,
        /// Nothing stands after it in its block.
        last: bool,
    },
}

pub(crate) fn value<'a>(v: &'a Value, see: &mut dyn FnMut(Node<'a>)) {
    match v {
        Value::Expr(e) => expr(e, see),
        Value::Block(b) => block(b, see),
        Value::Match(m) => arms(m, see),
    }
}

pub(crate) fn block<'a>(b: &'a Block, see: &mut dyn FnMut(Node<'a>)) {
    for (i, s) in b.stmts.iter().enumerate() {
        see(Node::Stmt { stmt: s, last: i + 1 == b.stmts.len() });
        match &s.kind {
            StmtKind::Let { value: v, .. } | StmtKind::Return(Some(v)) => value(v, see),
            StmtKind::Return(None) => {}
            StmtKind::Assert(e) | StmtKind::Expr(e) => expr(e, see),
            StmtKind::Assign { place, value: v } => {
                // The place itself is no value, but the keys in it are.
                if let ExprKind::Index(_, keys) = &place.kind {
                    args(keys, see);
                }
                value(v, see);
            }
            StmtKind::For { iter, body, .. } => {
                expr(iter, see);
                block(body, see);
            }
            StmtKind::While { cond, body } => {
                expr(cond, see);
                block(body, see);
            }
            StmtKind::If(i) => branches(i, see),
            StmtKind::Match(m) => arms(m, see),
        }
    }
}

fn branches<'a>(i: &'a IfStmt, see: &mut dyn FnMut(Node<'a>)) {
    expr(&i.cond, see);
    block(&i.then, see);
    match &i.els {
        Some(Else::If(i)) => branches(i, see),
        Some(Else::Block(b)) => block(b, see),
        None => {}
    }
}

fn arms<'a>(m: &'a Match, see: &mut dyn FnMut(Node<'a>)) {
    expr(&m.scrutinee, see);
    m.arms.iter().for_each(|a| value(&a.value, see));
}

fn args<'a>(args: &'a [Arg], see: &mut dyn FnMut(Node<'a>)) {
    args.iter().for_each(|a| expr(&a.value, see));
}

pub(crate) fn expr<'a>(e: &'a Expr, see: &mut dyn FnMut(Node<'a>)) {
    see(Node::Expr(e));
    match &e.kind {
        ExprKind::Name(_) | ExprKind::Num(_) | ExprKind::Bool(_) | ExprKind::Text(_) | ExprKind::Hole(_) => {}
        ExprKind::Group { args: items, .. } | ExprKind::List(items) => args(items, see),
        ExprKind::Field(of, _) | ExprKind::Unary(_, of) | ExprKind::Sup(of, _) => expr(of, see),
        ExprKind::Call(callee, given) => {
            if let ExprKind::Field(of, method) = &callee.kind {
                expr(of, see);
                // What `is` takes is a pattern.
                if method.name == "is" {
                    return;
                }
            }
            args(given, see);
        }
        ExprKind::Index(of, keys) => {
            expr(of, see);
            args(keys, see);
        }
        ExprKind::Binary(_, a, b) | ExprKind::Else(a, b) => {
            expr(a, see);
            expr(b, see);
        }
        ExprKind::Compare(first, rest) => {
            expr(first, see);
            rest.iter().for_each(|(_, e)| expr(e, see));
        }
        ExprKind::Lambda(_, LambdaBody::Expr(body)) => expr(body, see),
        ExprKind::Lambda(_, LambdaBody::Block(body)) => block(body, see),
        ExprKind::Cond(cond, then, els) => [cond, then, els].into_iter().for_each(|e| expr(e, see)),
        // The data of a refusal is a value, its name is none.
        ExprKind::Fail(of) => {
            if let ExprKind::Call(_, data) = &of.kind {
                args(data, see);
            }
        }
        // A step of a test: who asks for the opposite of what it expects does so by name.
        ExprKind::Arrow(step, _) => expr(step, see),
    }
}
