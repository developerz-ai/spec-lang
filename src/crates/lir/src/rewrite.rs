//! Changing LIR trees in place: a pass says what it does to an expression or to a block, and [`inside`] and
//! [`statements`] take it everywhere else.

use crate::Lir;
use crate::node::*;
use crate::program::*;

/// A pass over bodies. What it does not override goes on into the parts.
pub trait Rewrite {
    fn expr(&mut self, e: &mut Expr) {
        inside(e, self);
    }
    fn block(&mut self, b: &mut Block) {
        statements(b, self);
    }
}

/// Every expression directly inside `e`, those of its patterns, lambdas and blocks included, in the order they run.
pub fn inside<R: Rewrite + ?Sized>(e: &mut Expr, r: &mut R) {
    let mut all = |xs: &mut Vec<Expr>| xs.iter_mut().for_each(|x| r.expr(x));
    match &mut e.kind {
        ExprKind::Unit
        | ExprKind::Bool(_)
        | ExprKind::Int(_)
        | ExprKind::Float(_)
        | ExprKind::Text(_)
        | ExprKind::Bytes(_)
        | ExprKind::Local(_)
        | ExprKind::Const(_)
        | ExprKind::State(_)
        | ExprKind::Variant { .. }
        | ExprKind::None
        | ExprKind::EffectRead { .. }
        | ExprKind::Hole(_) => {}
        ExprKind::Interp(parts) => {
            for p in parts {
                match p {
                    Part::Lit(_) => {}
                    Part::Show(x) => r.expr(x),
                }
            }
        }
        ExprKind::Some(x)
        | ExprKind::TryCall(x)
        | ExprKind::Cast(x)
        | ExprKind::ToData(x)
        | ExprKind::Project { value: x, .. }
        | ExprKind::Step { call: x, .. }
        | ExprKind::Await { start: x, .. }
        | ExprKind::Look { value: x, .. }
        | ExprKind::FromData { value: x, .. }
        | ExprKind::Field { recv: x, .. }
        | ExprKind::VariantField { recv: x, .. }
        | ExprKind::WorldState { recv: x, .. }
        | ExprKind::EventArg { recv: x, .. } => r.expr(x),
        ExprKind::Construct { args, .. }
        | ExprKind::CallFn { args, .. }
        | ExprKind::CallRule { args, .. }
        | ExprKind::Emit { args, .. }
        | ExprKind::Start { args, .. } => args.iter_mut().flatten().for_each(|a| r.expr(a)),
        ExprKind::Effect { args, .. }
        | ExprKind::Prim { args, .. }
        | ExprKind::Fail { args, .. }
        | ExprKind::All { branches: args, .. }
        | ExprKind::Engine { args, .. }
        | ExprKind::Tuple(args)
        | ExprKind::List(args)
        | ExprKind::SetOf(args) => all(args),
        ExprKind::Lambda(l) => match &mut l.body {
            LambdaBody::Expr(x) => r.expr(x),
            LambdaBody::Block(b) => r.block(b),
        },
        ExprKind::CallLambda { callee, args } => {
            r.expr(callee);
            args.iter_mut().for_each(|a| r.expr(a));
        }
        ExprKind::With { recv, changes, .. } => {
            r.expr(recv);
            changes.iter_mut().for_each(|(_, x)| r.expr(x));
        }
        ExprKind::Is { value, pat } => {
            r.expr(value);
            pattern(pat, r);
        }
        ExprKind::If { cond, then, els } => [cond, then, els].into_iter().for_each(|x| r.expr(x)),
        ExprKind::Logic { left, right, .. } => [left, right].into_iter().for_each(|x| r.expr(x)),
        ExprKind::Compare { first, links } => {
            r.expr(first);
            links.iter_mut().for_each(|(_, x)| r.expr(x));
        }
        ExprKind::Else { value, fallback, .. } => [value, fallback].into_iter().for_each(|x| r.expr(x)),
        ExprKind::Match { scrutinee, arms } => {
            r.expr(scrutinee);
            for a in arms {
                pattern(&mut a.pat, r);
                r.expr(&mut a.value);
            }
        }
        ExprKind::Block(b) => r.block(b),
        ExprKind::MapOf(pairs) => {
            for (k, v) in pairs {
                r.expr(k);
                r.expr(v);
            }
        }
        ExprKind::Range { lo, hi, .. } => [lo, hi].into_iter().for_each(|x| r.expr(x)),
        ExprKind::Race { branches, timeout, .. } => {
            timeout.iter_mut().for_each(|x| r.expr(x));
            branches.iter_mut().for_each(|x| r.expr(x));
        }
        ExprKind::Liveness { trace, here, within, pred } => {
            r.expr(trace);
            here.iter_mut().chain(within).for_each(|x| r.expr(x));
            r.expr(pred);
        }
        ExprKind::Iter { source, stages, sink } => {
            r.expr(source);
            stages.iter_mut().map(Stage::expr_mut).chain(sink.exprs_mut()).for_each(|x| r.expr(x));
        }
    }
}

fn pattern<R: Rewrite + ?Sized>(p: &mut Pat, r: &mut R) {
    for s in &mut p.steps {
        match s {
            PatStep::Equals { value, .. } => r.expr(value),
            PatStep::Within { lo, hi, .. } => {
                r.expr(lo);
                r.expr(hi);
            }
            PatStep::Tag { .. }
            | PatStep::Event { .. }
            | PatStep::Error { .. }
            | PatStep::Never
            | PatStep::Bind { .. } => {}
        }
    }
}

/// The parts of every statement of a block.
pub fn statements<R: Rewrite + ?Sized>(b: &mut Block, r: &mut R) {
    b.stmts.iter_mut().for_each(|s| statement(s, r));
}

/// The parts of one statement, its nested blocks included.
pub fn statement<R: Rewrite + ?Sized>(s: &mut Stmt, r: &mut R) {
    match &mut s.kind {
        StmtKind::Let { value, .. } => r.expr(value),
        StmtKind::Assign { place, value } => {
            r.expr(value);
            keys(place, r);
        }
        StmtKind::Mutate { place, args, was, .. } => {
            args.iter_mut().for_each(|a| r.expr(a));
            keys(place, r);
            was.iter_mut().for_each(|x| r.expr(&mut x.read));
        }
        StmtKind::Expr(e) | StmtKind::Assert(e) => r.expr(e),
        StmtKind::Return(v) => v.iter_mut().for_each(|e| r.expr(e)),
        StmtKind::For { iter, body, .. } => {
            r.expr(iter);
            r.block(body);
        }
        StmtKind::While { cond, body } => {
            r.expr(cond);
            r.block(body);
        }
        StmtKind::If { cond, then, els } => {
            r.expr(cond);
            r.block(then);
            els.iter_mut().for_each(|b| r.block(b));
        }
        StmtKind::Match { scrutinee, arms } => {
            r.expr(scrutinee);
            for a in arms {
                pattern(&mut a.pat, r);
                r.block(&mut a.body);
            }
        }
        StmtKind::Expect { subject, expect } => {
            r.expr(subject);
            match expect {
                Expected::Value(x) => r.expr(x),
                Expected::Fail { args, .. } => args.iter_mut().for_each(|a| r.expr(a)),
            }
        }
    }
}

fn keys<R: Rewrite + ?Sized>(p: &mut Place, r: &mut R) {
    for s in &mut p.path {
        match s {
            PlaceStep::Field { .. } => {}
            PlaceStep::MapKey(k) | PlaceStep::ListIndex(k) | PlaceStep::ArrayIndex(k) => r.expr(k),
        }
    }
}

/// What a rule evaluates when it is called: its guards, contracts and body. Not its defaults, which name no effect.
pub fn rule<R: Rewrite + ?Sized>(d: &mut Rule, r: &mut R) {
    for g in &mut d.guards {
        r.expr(&mut g.cond);
        g.error.args.iter_mut().for_each(|a| r.expr(a));
    }
    d.pre.iter_mut().for_each(|c| r.expr(&mut c.cond));
    d.olds.iter_mut().for_each(|(_, e)| r.expr(e));
    body(&mut d.body, r);
    d.post.iter_mut().for_each(|c| r.expr(&mut c.cond));
}

fn body<R: Rewrite + ?Sized>(b: &mut Body, r: &mut R) {
    match b {
        Body::Expr(e) | Body::Machine(e) => r.expr(e),
        Body::Extern(_) | Body::Template => {}
    }
}

/// Every body of a program that may have an effect: of its rules, its tests and their `@given`, its laws, and what a
/// pretend answers.
pub fn program<R: Rewrite + ?Sized>(lir: &mut Lir, r: &mut R) {
    lir.rules.iter_mut().for_each(|d| rule(d, r));
    let arms = lir.pretends.iter_mut().flat_map(|p| p.arms.iter_mut().flatten());
    arms.for_each(|arm| r.expr(&mut arm.body));
    for t in &mut lir.tests {
        givens(&mut t.given, r);
        r.block(&mut t.body);
    }
    for l in &mut lir.laws {
        givens(&mut l.given, r);
        r.expr(&mut l.body);
    }
}

fn givens<R: Rewrite + ?Sized>(all: &mut [Given], r: &mut R) {
    for g in all {
        match g {
            Given::Place { place, value } => {
                keys(place, r);
                r.expr(value);
            }
            Given::Do(value) | Given::Join { call: value, .. } => r.expr(value),
            Given::Test(_) | Given::Install { .. } => {}
        }
    }
}
