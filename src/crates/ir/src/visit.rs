//! Walking expressions, every sub-expression once, lambda bodies included; and what a declaration writes.

use crate::expr::*;
use crate::ids::{DeclRef, RuleId};
use crate::program::{Case, Given, Param, Program, TypeDef};
use crate::ty::{Claim, Ty};

/// Call `f` on `e` and every expression inside it, pre-order. Lambda bodies
/// are followed through the program's lambda table; types' claims are not.
pub fn walk_expr<'a>(p: &'a Program, e: &'a Expr, f: &mut dyn FnMut(&'a Expr)) {
    f(e);
    let mut go = |x: &'a Expr| walk_expr(p, x, f);
    match &e.kind {
        ExprKind::Unit
        | ExprKind::Bool(_)
        | ExprKind::Int(_)
        | ExprKind::Text(_)
        | ExprKind::Local(_)
        | ExprKind::Const(_)
        | ExprKind::State(_)
        | ExprKind::Variant { .. }
        | ExprKind::EffectRead(_)
        | ExprKind::Hole(_) => {}
        ExprKind::Interp(parts) => parts.iter().for_each(|x| {
            if let InterpPart::Expr(x) = x {
                go(x)
            }
        }),
        ExprKind::Call { args, .. } => args.iter().flatten().for_each(go),
        ExprKind::CallValue { callee, args } => {
            go(callee);
            args.iter().for_each(go);
        }
        ExprKind::Method { recv, args, .. } => {
            go(recv);
            args.iter().for_each(|a| go(&a.value));
        }
        ExprKind::Prop { recv, .. } => go(recv),
        ExprKind::Index { recv, key } => {
            go(recv);
            go(key);
        }
        ExprKind::With { recv, fields } => {
            go(recv);
            fields.iter().for_each(|(_, x)| go(x));
        }
        ExprKind::Is { value, pattern } => {
            go(value);
            walk_pattern(pattern, &mut go);
        }
        ExprKind::Unary(_, x) => go(x),
        ExprKind::Binary(_, l, r) => {
            go(l);
            go(r);
        }
        ExprKind::Compare(first, rest) => {
            go(first);
            rest.iter().for_each(|(_, x)| go(x));
        }
        ExprKind::Range { lo, hi, .. } => {
            go(lo);
            go(hi);
        }
        ExprKind::Tuple(xs) | ExprKind::List(xs) | ExprKind::SetOf(xs) => xs.iter().for_each(go),
        ExprKind::MapOf(pairs) => pairs.iter().for_each(|(k, v)| {
            go(k);
            go(v);
        }),
        ExprKind::Lambda(id) => match &p.lambda(*id).body {
            LambdaBody::Expr(x) => go(x),
            LambdaBody::Block(b) => walk_block(p, b, &mut go),
        },
        ExprKind::If { cond, then, els } => {
            go(cond);
            go(then);
            go(els);
        }
        ExprKind::Else { value, fallback, .. } => {
            go(value);
            go(fallback);
        }
        ExprKind::Fail(fl) => fl.args.iter().for_each(go),
        ExprKind::Match { scrutinee, arms } => {
            go(scrutinee);
            for a in arms {
                walk_pattern(&a.pattern, &mut go);
                go(&a.value);
            }
        }
        ExprKind::Block(b) => walk_block(p, b, &mut go),
    }
}

/// Every expression in a pattern (literals and compared names).
fn walk_pattern<'a>(pat: &'a Pattern, f: &mut dyn FnMut(&'a Expr)) {
    match pat {
        Pattern::Value(e) => f(e),
        Pattern::Variant { args, .. } | Pattern::Call { args, .. } => {
            args.iter().for_each(|a| walk_pattern(&a.pattern, f))
        }
        Pattern::Tuple(ps) => ps.iter().for_each(|x| walk_pattern(x, f)),
        Pattern::Wild | Pattern::Bind(_) => {}
    }
}

/// Every expression in a block's statements, places' indexes included.
pub fn walk_block<'a>(p: &'a Program, b: &'a Block, f: &mut dyn FnMut(&'a Expr)) {
    for s in &b.stmts {
        walk_stmt(p, s, f);
    }
}

pub fn walk_stmt<'a>(p: &'a Program, s: &'a Stmt, f: &mut dyn FnMut(&'a Expr)) {
    let place = |pl: &'a Place, f: &mut dyn FnMut(&'a Expr)| {
        for st in &pl.path {
            if let PlaceStep::Index(k) = st {
                f(k);
            }
        }
    };
    match &s.kind {
        StmtKind::Let { value, .. } => walk_expr(p, value, f),
        StmtKind::Assign { place: pl, value } => {
            place(pl, &mut |x| walk_expr(p, x, f));
            walk_expr(p, value, f);
        }
        StmtKind::Mutate { place: pl, args, .. } => {
            place(pl, &mut |x| walk_expr(p, x, f));
            args.iter().for_each(|x| walk_expr(p, x, f));
        }
        StmtKind::Expr(e) | StmtKind::Assert(e) => walk_expr(p, e, f),
        StmtKind::Return(e) => e.iter().for_each(|x| walk_expr(p, x, f)),
        StmtKind::For { iter, body, .. } => {
            walk_expr(p, iter, f);
            walk_block(p, body, f);
        }
        StmtKind::While { cond, body } => {
            walk_expr(p, cond, f);
            walk_block(p, body, f);
        }
        StmtKind::If { cond, then, els } => {
            walk_expr(p, cond, f);
            walk_block(p, then, f);
            els.iter().for_each(|b| walk_block(p, b, f));
        }
        StmtKind::Expect { subject, expect } => {
            walk_expr(p, subject, f);
            match expect {
                Expect::Value(e) => walk_expr(p, e, f),
                Expect::Fail(fl) => fl.args.iter().for_each(|x| walk_expr(p, x, f)),
            }
        }
    }
}

/// Call `f` on every statement under `e`: statements of blocks used as
/// values, of lambda bodies, and of nested `for`, `while` and `if`.
pub fn walk_stmts_in_expr<'a>(p: &'a Program, e: &'a Expr, f: &mut dyn FnMut(&'a Stmt)) {
    let mut blocks = Vec::new();
    walk_expr(p, e, &mut |x| blocks.extend(block_of(p, x)));
    // `walk_expr` already descends into nested blocks' expressions, so each
    // block is visited once here, without recursing into its child blocks.
    for b in blocks {
        stmts_shallow(b, f);
    }
}

/// [`walk_stmts_in_expr`] for a block: its own statements, then those under its expressions.
fn walk_stmts_in_block<'a>(p: &'a Program, b: &'a Block, f: &mut dyn FnMut(&'a Stmt)) {
    stmts_shallow(b, f);
    let mut blocks = Vec::new();
    walk_block(p, b, &mut |x| blocks.extend(block_of(p, x)));
    for b in blocks {
        stmts_shallow(b, f);
    }
}

/// The block `x` is, or the one its lambda runs.
fn block_of<'a>(p: &'a Program, x: &'a Expr) -> Option<&'a Block> {
    match &x.kind {
        ExprKind::Block(b) => Some(b),
        ExprKind::Lambda(id) => match &p.lambda(*id).body {
            LambdaBody::Block(b) => Some(b),
            LambdaBody::Expr(_) => None,
        },
        _ => None,
    }
}

fn stmts_shallow<'a>(b: &'a Block, f: &mut dyn FnMut(&'a Stmt)) {
    for s in &b.stmts {
        f(s);
        match &s.kind {
            StmtKind::For { body, .. } | StmtKind::While { body, .. } => stmts_shallow(body, f),
            StmtKind::If { then, els, .. } => {
                stmts_shallow(then, f);
                if let Some(e) = els {
                    stmts_shallow(e, f);
                }
            }
            _ => {}
        }
    }
}

/// Every named type a type mentions, claims' expressions excluded.
pub fn named_types(t: &Ty, out: &mut Vec<crate::ids::TypeId>) {
    match t {
        Ty::Named(id) => out.push(*id),
        Ty::Option(x) | Ty::List(x) | Ty::Set(x) => named_types(x, out),
        Ty::Map(k, v) => {
            named_types(k, out);
            named_types(v, out);
        }
        Ty::Tuple(xs) => xs.iter().for_each(|x| named_types(x, out)),
        Ty::Where(b, _) => named_types(b, out),
        _ => {}
    }
}

/// Every claim written in a type; a named type's claims are its own.
pub fn claims_in<'a>(t: &'a Ty, out: &mut Vec<&'a Claim>) {
    match t {
        Ty::Option(x) | Ty::List(x) | Ty::Set(x) => claims_in(x, out),
        Ty::Map(k, v) => {
            claims_in(k, out);
            claims_in(v, out);
        }
        Ty::Tuple(xs) => xs.iter().for_each(|x| claims_in(x, out)),
        Ty::Where(b, c) => {
            claims_in(b, out);
            out.push(c);
        }
        _ => {}
    }
}

/// Every type a `let` or a `var` under `e` writes.
pub fn let_types<'a>(p: &'a Program, e: &'a Expr) -> Vec<&'a Ty> {
    let mut out = Vec::new();
    walk_stmts_in_expr(p, e, &mut |s| out.extend(let_type(s)));
    out
}

fn let_type(s: &Stmt) -> Option<&Ty> {
    match &s.kind {
        StmtKind::Let { ty, .. } => ty.as_ref(),
        _ => None,
    }
}

/// Every type declaration `d` writes: in its signature or its fields, then in the `let`s of its bodies.
pub fn types_of(p: &Program, d: DeclRef) -> Vec<&Ty> {
    let mut out: Vec<&Ty> = Vec::new();
    match d {
        DeclRef::Type(t) => match &p.ty(t).def {
            TypeDef::Alias(a) => out.push(a),
            TypeDef::Record(fields) => out.extend(fields.iter().map(|f| &f.ty)),
            TypeDef::Sum(variants) => out.extend(variants.iter().flat_map(|v| &v.fields).map(|f| &f.ty)),
            TypeDef::Rules(_) => {}
        },
        DeclRef::Const(c) => out.extend(&p.constant(c).ty),
        DeclRef::State(s) => out.push(&p.state(s).ty),
        DeclRef::Fn(f) => out.extend(p.func(f).params.iter().map(|x| &x.ty).chain(&p.func(f).result)),
        DeclRef::Rule(r) => out.extend(p.rule(r).params.iter().map(|x| &x.ty).chain(&p.rule(r).result)),
        DeclRef::Test(t) => {
            out.extend(p.test(t).params.iter().map(|x| &x.ty).chain(&p.test(t).result));
            walk_stmts_in_block(p, &p.test(t).body, &mut |s| out.extend(let_type(s)));
        }
        DeclRef::Law(l) => out.extend(p.law(l).params.iter().map(|x| &x.ty)),
        DeclRef::App(_) => {}
    }
    for e in exprs_of(p, d) {
        out.extend(let_types(p, e));
    }
    out
}

/// Every expression `d` holds, but the claims of its types and the steps of a test's body.
pub fn exprs_of(p: &Program, d: DeclRef) -> Vec<&Expr> {
    fn defaults(params: &[Param]) -> impl Iterator<Item = &Expr> {
        params.iter().filter_map(|x| x.default.as_ref())
    }
    fn cases(cases: &[Case]) -> impl Iterator<Item = &Expr> {
        cases.iter().flat_map(|c| {
            let expected = match &c.expect {
                Expect::Value(e) => std::slice::from_ref(e),
                Expect::Fail(f) => f.args.as_slice(),
            };
            c.args.iter().flatten().chain(expected)
        })
    }
    match d {
        DeclRef::Type(t) => match &p.ty(t).def {
            TypeDef::Record(fields) => fields.iter().filter_map(|f| f.default.as_ref()).collect(),
            _ => Vec::new(),
        },
        DeclRef::Const(c) => vec![&p.constant(c).value],
        DeclRef::State(s) => p.state(s).init.iter().collect(),
        DeclRef::Fn(f) => {
            let f = p.func(f);
            defaults(&f.params).chain([&f.body]).chain(cases(&f.cases)).collect()
        }
        DeclRef::Rule(r) => {
            let r = p.rule(r);
            defaults(&r.params).chain(r.guards.iter().map(|g| &g.cond)).chain([&r.body]).collect()
        }
        DeclRef::Test(t) => {
            let t = p.test(t);
            let given = t.given.iter().filter_map(|g| match g {
                Given::State { value, .. } => Some(value),
                Given::Test { .. } => None,
            });
            defaults(&t.params).chain(given).chain(cases(&t.cases)).collect()
        }
        DeclRef::Law(l) => defaults(&p.law(l).params).chain([&p.law(l).body]).collect(),
        DeclRef::App(_) => Vec::new(),
    }
}

/// Whether a call of `r` can reach a `foreign` fn or rule through its guards
/// and body.
pub fn reaches_foreign(prog: &Program, r: RuleId) -> bool {
    let mut seen = vec![Callee::Rule(r)];
    let mut todo = vec![Callee::Rule(r)];
    while let Some(c) = todo.pop() {
        let exprs: Vec<&Expr> = match c {
            Callee::Fn(f) if prog.func(f).foreign.is_some() => return true,
            Callee::Rule(x) if prog.rule(x).foreign.is_some() => return true,
            Callee::Fn(f) => vec![&prog.func(f).body],
            Callee::Rule(x) => prog.rule(x).guards.iter().map(|g| &g.cond).chain([&prog.rule(x).body]).collect(),
            _ => continue,
        };
        for e in exprs {
            walk_expr(prog, e, &mut |x| {
                if let ExprKind::Call { callee: c @ (Callee::Fn(_) | Callee::Rule(_)), .. } = &x.kind
                    && !seen.contains(c)
                {
                    seen.push(*c);
                    todo.push(*c);
                }
            });
        }
    }
    false
}
