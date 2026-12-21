//! What each declaration refers to, and how: the one graph that the lints, the diagrams and the hashes read.
//!
//! It is read off the IR, so a rule set named in a `Trace[...]` shows as its
//! rules. Which word names what is in [`Program::names`].

use crate::expr::*;
use crate::ids::*;
use crate::program::*;
use crate::shape::open;
use crate::ty::Ty;
use crate::visit::walk_expr;
use std::collections::{BTreeMap, BTreeSet};

/// How one declaration refers to another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RefKind {
    Calls,
    Reads,
    Writes,
    Constructs,
    /// An outside effect is requested (`out.line`).
    Emits,
    /// Named in a signature, a field, a claim or a type body.
    Uses,
    /// Named in a pattern of `match` or `.is(...)`.
    Matches,
    /// A law or test ranges over traces of this rule.
    Traces,
    /// A test starts from this test's end world.
    Given,
    /// A test's `@given` sets this state.
    Sets,
    /// An app exposes this rule.
    Exposes,
}

impl RefKind {
    pub fn as_str(self) -> &'static str {
        match self {
            RefKind::Calls => "calls",
            RefKind::Reads => "reads",
            RefKind::Writes => "writes",
            RefKind::Constructs => "constructs",
            RefKind::Emits => "emits",
            RefKind::Uses => "uses",
            RefKind::Matches => "matches",
            RefKind::Traces => "traces",
            RefKind::Given => "given",
            RefKind::Sets => "sets",
            RefKind::Exposes => "exposes",
        }
    }
}

/// Where in a declaration a reference is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Phase {
    /// Parameters, result, fields, a `type` body, `@given`.
    Signature,
    /// A `@guard` clause: runs before the body, and is all a refused call runs.
    Guard,
    Body,
    /// A `@cases` row: a test of the declaration, not part of what it does.
    Cases,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Target {
    Decl(DeclRef),
    /// A library handler's operation (`out.line`, `out.text`): the world outside.
    Out,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Ref {
    pub kind: RefKind,
    pub to: Target,
    pub phase: Phase,
}

/// Every reference written in `d`, in source order, each once.
pub fn refs_of(p: &Program, d: DeclRef) -> Vec<Ref> {
    let mut c = Collector { p, refs: Vec::new(), phase: Phase::Signature };
    c.decl(d);
    c.refs
}

/// The states a law, or a `fn` it hands its trace, reads from the worlds of the trace: `w.tasks`. Only a type tells
/// that from a field, and the IR has none for it: a field with the name of a state counts as one.
pub fn world_reads(p: &Program, d: DeclRef) -> BTreeSet<StateId> {
    let (params, body) = match d {
        DeclRef::Fn(f) => (&p.func(f).params, &p.func(f).body),
        DeclRef::Law(l) => (&p.law(l).params, &p.law(l).body),
        _ => return BTreeSet::new(),
    };
    if !params.iter().any(|x| matches!(open(p, &x.ty).0, Ty::Trace(_))) {
        return BTreeSet::new();
    }
    let mut names = BTreeSet::new();
    walk_expr(p, body, &mut |e| {
        if let ExprKind::Prop { name, .. } = &e.kind {
            names.insert(name.as_str());
        }
    });
    let states = p.states.iter().enumerate().filter(|(_, s)| names.contains(s.info.name.as_str()));
    states.map(|(i, _)| StateId(next_id(i))).collect()
}

/// Per declaration, every other one it leans on.
pub fn decl_refs(p: &Program) -> BTreeMap<DeclRef, BTreeSet<DeclRef>> {
    let decls = p.modules.iter().flat_map(|m| m.decls.iter().copied());
    let to = |d: DeclRef| {
        let refs = refs_of(p, d).into_iter().filter_map(|r| match r.to {
            Target::Decl(to) => Some(to),
            Target::Out => None,
        });
        refs.chain(world_reads(p, d).into_iter().map(DeclRef::State)).filter(|to| *to != d).collect()
    };
    decls.map(|d| (d, to(d))).collect()
}

struct Collector<'a> {
    p: &'a Program,
    refs: Vec<Ref>,
    phase: Phase,
}

impl Collector<'_> {
    fn push(&mut self, kind: RefKind, to: Target) {
        let r = Ref { kind, to, phase: self.phase };
        if !self.refs.contains(&r) {
            self.refs.push(r);
        }
    }

    fn to(&mut self, kind: RefKind, d: DeclRef) {
        self.push(kind, Target::Decl(d));
    }

    fn decl(&mut self, r: DeclRef) {
        let p = self.p;
        match r {
            DeclRef::Type(id) => match &p.ty(id).def {
                TypeDef::Alias(ty) => self.ty(ty),
                TypeDef::Record(fields) => self.fields(fields),
                TypeDef::Sum(variants) => variants.iter().for_each(|v| self.fields(&v.fields)),
                TypeDef::Rules(rules) => rules.iter().for_each(|r| self.to(RefKind::Traces, DeclRef::Rule(*r))),
            },
            DeclRef::Const(id) => {
                let c = p.constant(id);
                c.ty.iter().for_each(|t| self.ty(t));
                self.phase = Phase::Body;
                self.expr(&c.value);
            }
            DeclRef::State(id) => {
                let s = p.state(id);
                self.ty(&s.ty);
                self.phase = Phase::Body;
                s.init.iter().for_each(|e| self.expr(e));
            }
            DeclRef::Fn(id) => {
                let f = p.func(id);
                self.params(&f.params);
                f.result.iter().for_each(|t| self.ty(t));
                self.phase = Phase::Body;
                self.expr(&f.body);
                self.cases(&f.cases);
            }
            DeclRef::Rule(id) => {
                let rule = p.rule(id);
                self.params(&rule.params);
                rule.result.iter().for_each(|t| self.ty(t));
                self.phase = Phase::Guard;
                rule.guards.iter().for_each(|g| self.expr(&g.cond));
                self.phase = Phase::Body;
                self.expr(&rule.body);
            }
            DeclRef::Test(id) => {
                let t = p.test(id);
                self.params(&t.params);
                for g in &t.given {
                    match g {
                        Given::State { state, value, .. } => {
                            self.to(RefKind::Sets, DeclRef::State(*state));
                            self.expr(value);
                        }
                        Given::Test { test, .. } => self.to(RefKind::Given, DeclRef::Test(*test)),
                    }
                }
                self.phase = Phase::Body;
                self.block(&t.body);
                self.cases(&t.cases);
            }
            DeclRef::Law(id) => {
                let l = p.law(id);
                self.params(&l.params);
                self.phase = Phase::Body;
                self.expr(&l.body);
            }
            DeclRef::App(id) => p.app(id).named().into_iter().for_each(|d| self.to(RefKind::Exposes, d)),
        }
    }

    fn cases(&mut self, cases: &[Case]) {
        self.phase = Phase::Cases;
        for c in cases {
            c.args.iter().flatten().for_each(|e| self.expr(e));
            self.expect(&c.expect);
        }
    }

    fn params(&mut self, params: &[Param]) {
        for x in params {
            self.ty(&x.ty);
            x.default.iter().for_each(|e| self.expr(e));
        }
    }

    fn fields(&mut self, fields: &[Field]) {
        for x in fields {
            self.ty(&x.ty);
            x.default.iter().for_each(|e| self.expr(e));
        }
    }

    fn ty(&mut self, ty: &Ty) {
        match ty {
            Ty::Unit | Ty::Bool | Ty::Int | Ty::Text | Ty::Range { .. } => {}
            Ty::Named(id) => self.to(RefKind::Uses, DeclRef::Type(*id)),
            Ty::Option(t) | Ty::List(t) | Ty::Set(t) => self.ty(t),
            Ty::Map(k, v) => {
                self.ty(k);
                self.ty(v);
            }
            Ty::Tuple(ts) => ts.iter().for_each(|t| self.ty(t)),
            Ty::Where(base, claim) => {
                self.ty(base);
                self.expr(&claim.expr);
            }
            Ty::Trace(rules) => rules.iter().for_each(|r| self.to(RefKind::Traces, DeclRef::Rule(*r))),
        }
    }

    fn expect(&mut self, e: &Expect) {
        match e {
            Expect::Value(v) => self.expr(v),
            Expect::Fail(f) => f.args.iter().for_each(|a| self.expr(a)),
        }
    }

    fn block(&mut self, b: &Block) {
        b.stmts.iter().for_each(|s| self.stmt(s));
    }

    fn stmt(&mut self, s: &Stmt) {
        match &s.kind {
            StmtKind::Let { ty, value, .. } => {
                ty.iter().for_each(|t| self.ty(t));
                self.expr(value);
            }
            StmtKind::Assign { place, value } => {
                self.expr(value);
                self.place(place);
            }
            StmtKind::Mutate { place, args, .. } => {
                args.iter().for_each(|a| self.expr(a));
                self.place(place);
            }
            StmtKind::Expr(e) | StmtKind::Assert(e) => self.expr(e),
            StmtKind::Return(e) => e.iter().for_each(|e| self.expr(e)),
            StmtKind::For { iter, body, .. } => {
                self.expr(iter);
                self.block(body);
            }
            StmtKind::While { cond, body } => {
                self.expr(cond);
                self.block(body);
            }
            StmtKind::If { cond, then, els } => {
                self.expr(cond);
                self.block(then);
                els.iter().for_each(|b| self.block(b));
            }
            StmtKind::Expect { subject, expect } => {
                self.expr(subject);
                self.expect(expect);
            }
        }
    }

    fn place(&mut self, place: &Place) {
        for step in &place.path {
            if let PlaceStep::Index(key) = step {
                self.expr(key);
            }
        }
        if let PlaceRoot::State(s) = &place.root {
            self.to(RefKind::Writes, DeclRef::State(*s));
        }
    }

    fn pat_args(&mut self, args: &[PatArg]) {
        args.iter().for_each(|a| self.pattern(&a.pattern));
    }

    fn pattern(&mut self, pat: &Pattern) {
        match pat {
            Pattern::Wild | Pattern::Bind(_) => {}
            Pattern::Value(e) => self.expr(e),
            Pattern::Variant { ty, args, .. } => {
                self.to(RefKind::Matches, DeclRef::Type(*ty));
                self.pat_args(args);
            }
            Pattern::Tuple(ps) => ps.iter().for_each(|x| self.pattern(x)),
            Pattern::Call { rule, args } => {
                self.to(RefKind::Matches, DeclRef::Rule(*rule));
                self.pat_args(args);
            }
        }
    }

    fn arm(&mut self, arm: &Arm) {
        self.pattern(&arm.pattern);
        self.expr(&arm.value);
    }

    fn expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Unit
            | ExprKind::Bool(_)
            | ExprKind::Int(_)
            | ExprKind::Text(_)
            | ExprKind::Local(_)
            | ExprKind::Hole(_) => {}
            ExprKind::EffectRead(_) => self.push(RefKind::Reads, Target::Out),
            ExprKind::Interp(parts) => {
                for part in parts {
                    if let InterpPart::Expr(x) = part {
                        self.expr(x);
                    }
                }
            }
            ExprKind::Const(id) => self.to(RefKind::Reads, DeclRef::Const(*id)),
            ExprKind::State(id) => self.to(RefKind::Reads, DeclRef::State(*id)),
            ExprKind::Variant { ty, .. } => self.to(RefKind::Constructs, DeclRef::Type(*ty)),
            ExprKind::Call { callee, args } => {
                match callee {
                    Callee::Fn(id) => self.to(RefKind::Calls, DeclRef::Fn(*id)),
                    Callee::Rule(id) => self.to(RefKind::Calls, DeclRef::Rule(*id)),
                    Callee::Record(id) | Callee::Variant(id, _) => self.to(RefKind::Constructs, DeclRef::Type(*id)),
                    Callee::Effect(_) => self.push(RefKind::Emits, Target::Out),
                }
                args.iter().flatten().for_each(|a| self.expr(a));
            }
            ExprKind::CallValue { callee, args } => {
                self.expr(callee);
                args.iter().for_each(|a| self.expr(a));
            }
            ExprKind::Method { recv, args, .. } => {
                self.expr(recv);
                args.iter().for_each(|a| self.expr(&a.value));
            }
            ExprKind::Prop { recv, .. } => self.expr(recv),
            ExprKind::Index { recv, key } => {
                self.expr(recv);
                self.expr(key);
            }
            ExprKind::With { recv, fields } => {
                self.expr(recv);
                fields.iter().for_each(|(_, v)| self.expr(v));
            }
            ExprKind::Is { value, pattern } => {
                self.expr(value);
                self.pattern(pattern);
            }
            ExprKind::Unary(_, x) => self.expr(x),
            ExprKind::Binary(_, a, b) => {
                self.expr(a);
                self.expr(b);
            }
            ExprKind::Compare(first, rest) => {
                self.expr(first);
                rest.iter().for_each(|(_, x)| self.expr(x));
            }
            ExprKind::Range { lo, hi, .. } => {
                self.expr(lo);
                self.expr(hi);
            }
            ExprKind::Tuple(xs) | ExprKind::List(xs) | ExprKind::SetOf(xs) => xs.iter().for_each(|x| self.expr(x)),
            ExprKind::MapOf(pairs) => {
                for (k, v) in pairs {
                    self.expr(k);
                    self.expr(v);
                }
            }
            ExprKind::Lambda(id) => match &self.p.lambda(*id).body {
                LambdaBody::Expr(x) => self.expr(x),
                LambdaBody::Block(b) => self.block(b),
            },
            ExprKind::If { cond, then, els } => {
                self.expr(cond);
                self.expr(then);
                self.expr(els);
            }
            ExprKind::Else { value, fallback, .. } => {
                self.expr(value);
                self.expr(fallback);
            }
            ExprKind::Fail(f) => f.args.iter().for_each(|a| self.expr(a)),
            ExprKind::Match { scrutinee, arms } => {
                self.expr(scrutinee);
                arms.iter().for_each(|a| self.arm(a));
            }
            ExprKind::Block(b) => self.block(b),
        }
    }
}
