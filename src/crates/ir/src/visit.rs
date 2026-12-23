//! Walking expressions, every sub-expression once, lambda bodies included; and what a declaration writes.

use crate::expr::*;
use crate::ids::{ClaimId, DeclRef, RuleId, TypeId};
use crate::program::*;
use crate::ty::{Ty, TyArg};

/// Call `f` on `e` and every expression inside it, pre-order. Lambda bodies
/// are followed through the program's lambda table; types' claims are not.
pub fn walk_expr<'a>(p: &'a Program, e: &'a Expr, f: &mut dyn FnMut(&'a Expr)) {
    f(e);
    inside(p, e, &mut |x| walk_expr(p, x, f));
}

/// Call `go` on each expression that `e` is made of, in the order they stand, and on none inside those.
pub fn inside<'a>(p: &'a Program, e: &'a Expr, go: &mut dyn FnMut(&'a Expr)) {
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
        | ExprKind::Hole { .. }
        | ExprKind::Num(_)
        | ExprKind::Lit(_)
        | ExprKind::Generic(_)
        | ExprKind::Take { .. }
        | ExprKind::DeviceWrites(_) => {}
        ExprKind::Interp(parts) => parts.iter().for_each(|x| {
            if let InterpPart::Expr(x) = x {
                go(x)
            }
        }),
        ExprKind::Call { args, .. } | ExprKind::Emit { args, .. } | ExprKind::Start { args, .. } => {
            args.iter().flatten().for_each(go);
        }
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
        ExprKind::Is { value, pattern, .. } => {
            go(value);
            walk_pattern(pattern, go);
        }
        ExprKind::Unary(_, x)
        | ExprKind::Quant(x, _)
        | ExprKind::TryCall(x)
        | ExprKind::Premise(x)
        | ExprKind::ArrayFill(x)
        | ExprKind::Old(x)
        | ExprKind::Mint { value: x, .. }
        | ExprKind::LiveValues { world: x, .. } => go(x),
        ExprKind::Around { x, by } => {
            go(x);
            go(by);
        }
        ExprKind::All { branches } => branches.iter().for_each(|b| go(&b.value)),
        ExprKind::Race { branches, timeout } => {
            branches.iter().for_each(|b| go(&b.value));
            timeout.iter().for_each(|x| go(x));
        }
        ExprKind::Liveness { within, pred, .. } => {
            within.iter().for_each(|x| go(x));
            go(pred);
        }
        ExprKind::Borrow { place, .. } => keys(place).for_each(go),
        ExprKind::Atomic { place, args, .. } => {
            keys(place).for_each(&mut *go);
            args.iter().for_each(go);
        }
        ExprKind::Device { value, .. } => value.iter().for_each(|x| go(x)),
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
            LambdaBody::Block(b) => in_block(b, go),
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
        ExprKind::Fail(fl) => fl.args.iter().flatten().for_each(go),
        ExprKind::Match { scrutinee, arms } => {
            go(scrutinee);
            for a in arms {
                walk_pattern(&a.pattern, go);
                go(&a.value);
            }
        }
        ExprKind::Block(b) => in_block(b, go),
    }
}

/// Every expression in a pattern (literals and compared names).
fn walk_pattern<'a>(pat: &'a Pattern, f: &mut dyn FnMut(&'a Expr)) {
    match pat {
        Pattern::Value(e) => f(e),
        Pattern::Variant { args, .. }
        | Pattern::Record { args, .. }
        | Pattern::Failure { args, .. }
        | Pattern::Call { args, .. } => args.iter().for_each(|a| walk_pattern(&a.pattern, f)),
        Pattern::Tuple(ps, _) => ps.iter().for_each(|x| walk_pattern(x, f)),
        Pattern::Wild | Pattern::Bind(..) | Pattern::Range { .. } => {}
    }
}

/// Every expression in a block's statements, places' indexes included.
pub fn walk_block<'a>(p: &'a Program, b: &'a Block, f: &mut dyn FnMut(&'a Expr)) {
    in_block(b, &mut |x| walk_expr(p, x, f));
}

pub fn walk_stmt<'a>(p: &'a Program, s: &'a Stmt, f: &mut dyn FnMut(&'a Expr)) {
    in_stmt(s, &mut |x| walk_expr(p, x, f));
}

/// [`inside`] of a block: the expressions its statements are made of, those of the blocks in them too.
fn in_block<'a>(b: &'a Block, go: &mut dyn FnMut(&'a Expr)) {
    b.stmts.iter().for_each(|s| in_stmt(s, go));
}

fn in_stmt<'a>(s: &'a Stmt, go: &mut dyn FnMut(&'a Expr)) {
    match &s.kind {
        StmtKind::Let { value, .. } => go(value),
        StmtKind::Assign { place, value } => {
            keys(place).for_each(&mut *go);
            go(value);
        }
        StmtKind::Mutate { place, args, .. } => {
            keys(place).for_each(&mut *go);
            args.iter().for_each(go);
        }
        StmtKind::MemberCall { place, args, .. } => {
            keys(place).for_each(&mut *go);
            args.iter().for_each(|a| go(&a.value));
        }
        StmtKind::Match { scrutinee, arms } => {
            go(scrutinee);
            for a in arms {
                walk_pattern(&a.pattern, go);
                in_block(&a.body, go);
            }
        }
        StmtKind::Expr(e) | StmtKind::Assert(e) => go(e),
        StmtKind::Return(e) => e.iter().for_each(go),
        StmtKind::For { iter: e, body, .. } | StmtKind::While { cond: e, body } => {
            go(e);
            in_block(body, go);
        }
        StmtKind::If { cond, then, els } => {
            go(cond);
            in_block(then, go);
            els.iter().for_each(|b| in_block(b, go));
        }
        StmtKind::Expect { subject, expect } => {
            go(subject);
            in_expect(expect, go);
        }
    }
}

/// [`inside`] of what a test expects of a call.
pub fn in_expect<'a>(expect: &'a Expect, go: &mut dyn FnMut(&'a Expr)) {
    match expect {
        Expect::Value(e) => go(e),
        Expect::Fail(fl) => fl.args.iter().flatten().for_each(go),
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
pub fn walk_stmts_in_block<'a>(p: &'a Program, b: &'a Block, f: &mut dyn FnMut(&'a Stmt)) {
    stmts_shallow(b, f);
    let mut blocks = Vec::new();
    walk_block(p, b, &mut |x| blocks.extend(block_of(p, x)));
    for b in blocks {
        stmts_shallow(b, f);
    }
}

/// Call `f` on every block under `e`, those of lambdas and of statements included.
pub fn walk_blocks_in_expr<'a>(p: &'a Program, e: &'a Expr, f: &mut dyn FnMut(&'a Block)) {
    walk_expr(p, e, &mut |x| block_of(p, x).into_iter().for_each(&mut *f));
    walk_stmts_in_expr(p, e, &mut |s| blocks_in(s).into_iter().for_each(&mut *f));
}

/// [`walk_blocks_in_expr`] for a block: itself, then those under it.
pub fn walk_blocks<'a>(p: &'a Program, b: &'a Block, f: &mut dyn FnMut(&'a Block)) {
    f(b);
    walk_block(p, b, &mut |x| block_of(p, x).into_iter().for_each(&mut *f));
    walk_stmts_in_block(p, b, &mut |s| blocks_in(s).into_iter().for_each(&mut *f));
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
        blocks_in(s).into_iter().for_each(|b| stmts_shallow(b, f));
    }
}

/// The blocks that are parts of `s`, not those inside its expressions.
fn blocks_in(s: &Stmt) -> Vec<&Block> {
    match &s.kind {
        StmtKind::For { body, .. } | StmtKind::While { body, .. } => vec![body],
        StmtKind::If { then, els, .. } => [then].into_iter().chain(els).collect(),
        StmtKind::Match { arms, .. } => arms.iter().map(|a| &a.body).collect(),
        StmtKind::Let { .. }
        | StmtKind::Assign { .. }
        | StmtKind::Mutate { .. }
        | StmtKind::MemberCall { .. }
        | StmtKind::Expr(_)
        | StmtKind::Return(_)
        | StmtKind::Assert(_)
        | StmtKind::Expect { .. } => Vec::new(),
    }
}

/// Every declared type a type mentions, claims' expressions and brands excluded.
pub fn named_types(t: &Ty, out: &mut Vec<TypeId>) {
    if let Ty::Named(id, _) = t {
        out.push(*id);
    }
    t.inside().into_iter().for_each(|x| named_types(x, out));
}

/// Every claim written in a type, those inside it first; a named type's claims are its own.
pub fn claims_in(t: &Ty, out: &mut Vec<ClaimId>) {
    t.inside().into_iter().for_each(|x| claims_in(x, out));
    if let Ty::Where(_, claim) = t {
        out.push(claim.id);
    }
}

/// Every type written under `e`: on a `let` or a `var`, on a hole, and as an argument of a call.
pub fn types_in<'a>(p: &'a Program, e: &'a Expr) -> Vec<&'a Ty> {
    let mut out = Vec::new();
    walk_stmts_in_expr(p, e, &mut |s| out.extend(let_type(s)));
    walk_expr(p, e, &mut |x| types_at(x, &mut out));
    out
}

/// The types `e` itself writes.
fn types_at<'a>(e: &'a Expr, out: &mut Vec<&'a Ty>) {
    match &e.kind {
        ExprKind::Call { targs, .. } => out.extend(targs.iter().filter_map(TyArg::ty)),
        ExprKind::Hole { ty, .. } => out.extend(ty),
        _ => {}
    }
}

fn let_type(s: &Stmt) -> Option<&Ty> {
    match &s.kind {
        StmtKind::Let { ty, .. } => ty.as_ref(),
        _ => None,
    }
}

/// Every type declaration `d` writes: in its signature or its fields, then in its bodies.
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
            walk_block(p, &p.test(t).body, &mut |x| types_at(x, &mut out));
        }
        DeclRef::Law(l) => out.extend(p.law(l).params.iter().map(|x| &x.ty)),
        DeclRef::Event(e) => out.extend(p.event(e).params.iter().map(|x| &x.ty)),
        DeclRef::Handler(h) => {
            for op in &p.handler(h).ops {
                out.extend(op.params.iter().flatten().map(|x| &x.ty).chain(&op.result));
            }
        }
        DeclRef::Pretend(h) => {
            let h = p.pretend(h);
            out.extend(h.config.iter().chain(&h.state).map(|x| &x.ty));
        }
        DeclRef::Note(n) => out.extend(p.note(n).params.iter().filter_map(|x| x.ty.declared())),
        DeclRef::Kind(k) => match &p.kind(k).body {
            BodyRule::Of(ty) => out.push(ty),
            BodyRule::None | BodyRule::Own => {}
        },
        DeclRef::App(_) | DeclRef::Flow(_) | DeclRef::Device(_) => {}
    }
    for e in exprs_of(p, d) {
        out.extend(types_in(p, e));
    }
    out
}

/// Every expression `d` holds, but the claims of its types and the steps of a test's body.
pub fn exprs_of(p: &Program, d: DeclRef) -> Vec<&Expr> {
    let info = p.info(d);
    let mut out: Vec<&Expr> = info.labels.iter().filter_map(label).collect();
    out.extend(info.words.iter().flat_map(NoteUse::exprs));
    match d {
        DeclRef::Type(t) => match &p.ty(t).def {
            TypeDef::Record(fields) => fields.iter().for_each(|f| field(f, &mut out)),
            TypeDef::Sum(variants) => variants.iter().flat_map(|v| &v.fields).for_each(|f| field(f, &mut out)),
            TypeDef::Alias(_) | TypeDef::Rules(_) => {}
        },
        DeclRef::Const(c) => out.push(&p.constant(c).value),
        DeclRef::State(s) => out.extend(&p.state(s).init),
        DeclRef::Fn(f) => {
            let f = p.func(f);
            params(&f.params, &mut out);
            out.extend(f.access.iter().flat_map(guard));
            out.extend(f.pre.iter().map(|c| &c.cond));
            out.extend(f.body.expr());
            out.extend(f.post.iter().map(|c| &c.cond));
            cases(&f.cases, &mut out);
        }
        DeclRef::Rule(r) => {
            let r = p.rule(r);
            params(&r.params, &mut out);
            out.extend(r.triggers.iter().flat_map(Trigger::exprs));
            out.extend(r.entries.iter().flat_map(|n| keys(&n.place)));
            out.extend(called(r));
        }
        DeclRef::Test(t) => {
            let t = p.test(t);
            params(&t.params, &mut out);
            givens(&t.given, &mut out);
            cases(&t.cases, &mut out);
        }
        DeclRef::Law(l) => {
            params(&p.law(l).params, &mut out);
            givens(&p.law(l).given, &mut out);
            out.push(&p.law(l).body);
        }
        DeclRef::App(a) => out.extend(p.app(a).notes.iter().flat_map(NoteUse::exprs)),
        DeclRef::Event(e) => params(&p.event(e).params, &mut out),
        DeclRef::Handler(h) => p.handler(h).ops.iter().flat_map(|o| &o.params).for_each(|x| params(x, &mut out)),
        DeclRef::Pretend(h) => {
            let h = p.pretend(h);
            params(&h.config, &mut out);
            params(&h.state, &mut out);
            out.extend(h.arms.iter().flatten().map(|a| &a.body));
        }
        DeclRef::Note(n) => out.extend(p.note(n).params.iter().flat_map(|x| &x.default).flat_map(NoteValue::exprs)),
        DeclRef::Flow(_) | DeclRef::Kind(_) | DeclRef::Device(_) => {}
    }
    out
}

/// The keys a place goes through.
pub(crate) fn keys(place: &Place) -> impl Iterator<Item = &Expr> {
    place.path.iter().filter_map(|step| match step {
        PlaceStep::Index(k) => Some(k),
        PlaceStep::Field(_) => None,
    })
}

/// What a call of a rule evaluates, in its order: what it checks first, its body, what must hold after.
fn called(r: &RuleDecl) -> impl Iterator<Item = &Expr> {
    let moves = r.entry_moves.iter().flat_map(|m| keys(&m.place));
    let first = r.access.iter().flat_map(guard).chain(&r.idempotent).chain(moves).chain(r.pre.iter().map(|c| &c.cond));
    first.chain(r.guards.iter().flat_map(guard)).chain(r.body.expr()).chain(r.post.iter().map(|c| &c.cond))
}

fn guard(g: &Guard) -> impl Iterator<Item = &Expr> {
    std::iter::once(&g.cond).chain(g.error.args.iter().flatten())
}

/// The expression a label holds.
pub(crate) fn label(l: &Label) -> Option<&Expr> {
    match l {
        Label::Tenant(of) => of.as_ref(),
        Label::Pii | Label::Secret | Label::Readers(_) => None,
    }
}

fn field<'a>(f: &'a Field, out: &mut Vec<&'a Expr>) {
    out.extend(&f.default);
    out.extend(f.labels.iter().filter_map(label));
}

fn params<'a>(params: &'a [Param], out: &mut Vec<&'a Expr>) {
    for x in params {
        out.extend(&x.default);
        out.extend(x.labels.iter().filter_map(label));
    }
}

fn givens<'a>(given: &'a [Given], out: &mut Vec<&'a Expr>) {
    for g in given {
        match g {
            Given::Place { place, value, .. } => {
                out.extend(keys(place));
                out.push(value);
            }
            Given::Test { .. } => {}
            Given::Do { call, .. } => out.push(call),
            Given::Install { args, .. } => out.extend(args.iter().flatten()),
        }
    }
}

fn cases<'a>(cases: &'a [Case], out: &mut Vec<&'a Expr>) {
    for c in cases {
        out.extend(c.args.iter().flatten());
        match &c.expect {
            Expect::Value(e) => out.push(e),
            Expect::Fail(f) => out.extend(f.args.iter().flatten()),
        }
    }
}

/// Whether a call of `r` can reach a `foreign` fn or rule: through what it checks, its body, or what those cause.
pub fn reaches_foreign(prog: &Program, r: RuleId) -> bool {
    let mut seen = vec![Callee::Rule(r)];
    let mut todo = vec![Callee::Rule(r)];
    while let Some(c) = todo.pop() {
        let (body, exprs): (&Body, Vec<&Expr>) = match c {
            Callee::Fn(f) => {
                let f = prog.func(f);
                let conditions = f.pre.iter().chain(&f.post).map(|c| &c.cond);
                (&f.body, conditions.chain(f.body.expr()).collect())
            }
            Callee::Rule(r) => (&prog.rule(r).body, called(prog.rule(r)).collect()),
            Callee::Record(_)
            | Callee::Variant(..)
            | Callee::Effect(_)
            | Callee::Id
            | Callee::Token
            | Callee::Word(_)
            | Callee::OnType(..) => continue,
        };
        if body.foreign().is_some() {
            return true;
        }
        for e in exprs {
            walk_expr(prog, e, &mut |x| {
                let called = match &x.kind {
                    ExprKind::Call { callee: c @ (Callee::Fn(_) | Callee::Rule(_)), .. } => vec![*c],
                    ExprKind::Start { task, .. } => vec![Callee::Rule(*task)],
                    ExprKind::Emit { event, .. } => {
                        prog.event(*event).listeners.iter().map(|l| Callee::Rule(l.rule)).collect()
                    }
                    _ => return,
                };
                for c in called {
                    if !seen.contains(&c) {
                        seen.push(c);
                        todo.push(c);
                    }
                }
            });
        }
    }
    false
}
