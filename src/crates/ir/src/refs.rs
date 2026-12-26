//! What each declaration refers to, and how: the one graph that the lints, the diagrams and the hashes read.
//!
//! It is read off the IR, so a rule set named in a `Trace[...]` shows as its
//! rules. Which word names what is in [`Program::names`].

use crate::expr::*;
use crate::ids::*;
use crate::names::NameTarget;
use crate::program::*;
use crate::shape::open;
use crate::ty::{Brand, TraceSet, Ty, TyArg};
use crate::visit::{keys, walk_expr};
use spec_lang_syntax::Span;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// How one declaration refers to another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RefKind {
    Calls,
    Reads,
    Writes,
    Constructs,
    /// An outside effect is requested (`out.line`), or an event announced (`placed.emit(order)`).
    Emits,
    /// Named in a signature, a field, a claim, a type body, a trigger or a flow.
    Uses,
    /// Named in a pattern of `match` or `.is(...)`.
    Matches,
    /// A law ranges over traces of this rule.
    Traces,
    /// A test starts from this test's end world, or installs this handler.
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
    /// Parameters, result, fields, a `type` body, `@on`, `@given`.
    Signature,
    /// An `@access` clause of a call: asked before everything else, and of all the rows there are.
    Access,
    /// A `@guard`, a `@pre` condition: runs before the body, and is with the `@access` all a refused call runs.
    Guard,
    Body,
    /// A `@post`: asked of what the body leaves.
    Post,
    /// A `@cases` row: a test of the declaration, not part of what it does.
    Cases,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Target {
    Decl(DeclRef),
    /// A handler's operation (`out.line`, `out.text`): the world outside. A handler that the program declares is
    /// referred to as well.
    Out,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Ref {
    pub kind: RefKind,
    pub to: Target,
    pub phase: Phase,
}

/// Every reference written in `d`, in source order, each once; behind them the constants that only its types name.
pub fn refs_of(p: &Program, d: DeclRef) -> Vec<Ref> {
    let mut c = Collector { p, refs: Vec::new(), phase: Phase::Signature };
    c.decl(d);
    c.constants_of_types(d);
    c.refs
}

/// [`refs_of`] for whoever comes to one declaration again and again: each is read once.
pub(crate) struct Refs<'p> {
    pub(crate) p: &'p Program,
    known: RefCell<BTreeMap<DeclRef, Rc<[Ref]>>>,
}

impl<'p> Refs<'p> {
    pub(crate) fn of(p: &'p Program) -> Self {
        Refs { p, known: RefCell::default() }
    }

    pub(crate) fn by(&self, d: DeclRef) -> Rc<[Ref]> {
        self.known.borrow_mut().entry(d).or_insert_with(|| refs_of(self.p, d).into()).clone()
    }
}

/// The states a law, or a `fn` it hands its trace, reads from the worlds of the trace: `w.tasks`. Only a type tells
/// that from a field, and the IR has none for it: a field with the name of a state counts as one.
pub fn world_reads(p: &Program, d: DeclRef) -> BTreeSet<StateId> {
    let (params, body) = match d {
        DeclRef::Fn(f) => (&p.func(f).params, p.func(f).body.expr()),
        DeclRef::Law(l) => (&p.law(l).params, Some(&p.law(l).body)),
        _ => return BTreeSet::new(),
    };
    if !params.iter().any(|x| matches!(&*open(p, &x.ty).0, Ty::Trace(_))) {
        return BTreeSet::new();
    }
    let mut names = BTreeSet::new();
    if let Some(body) = body {
        walk_expr(p, body, &mut |e| {
            if let ExprKind::Prop { name, .. } = &e.kind {
                names.insert(name.as_str());
            }
        });
    }
    let states = p.states.iter().enumerate().filter(|(_, s)| names.contains(s.info.name.as_str()));
    states.map(|(i, _)| StateId(next_id(i))).collect()
}

/// Per declaration, every other one it leans on.
pub fn decl_refs(p: &Program) -> BTreeMap<DeclRef, BTreeSet<DeclRef>> {
    let to = |d: DeclRef| {
        let refs = refs_of(p, d).into_iter().filter_map(|r| match r.to {
            Target::Decl(to) => Some(to),
            Target::Out => None,
        });
        refs.chain(world_reads(p, d).into_iter().map(DeclRef::State)).filter(|to| *to != d).collect()
    };
    p.own().map(|d| (d, to(d))).collect()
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
        self.labels(&p.info(r).labels);
        self.words(&p.info(r).words);
        match r {
            DeclRef::Type(id) => {
                p.ty(id).tenant.and_then(|t| t.of).iter().for_each(|f| self.to(RefKind::Calls, DeclRef::Fn(*f)));
                match &p.ty(id).def {
                    TypeDef::Alias(ty) => self.ty(ty),
                    TypeDef::Record(fields) => self.fields(fields),
                    TypeDef::Sum(variants) => variants.iter().for_each(|v| self.fields(&v.fields)),
                    TypeDef::Rules(set) => self.traces(set),
                }
            }
            DeclRef::Const(id) => {
                let c = p.constant(id);
                c.ty.iter().for_each(|t| self.ty(t));
                self.phase = Phase::Body;
                self.expr(&c.value);
            }
            DeclRef::State(id) => {
                let s = p.state(id);
                self.ty(&s.ty);
                self.grants(&s.access);
                self.phase = Phase::Body;
                s.init.iter().for_each(|e| self.expr(e));
            }
            DeclRef::Fn(id) => {
                let f = p.func(id);
                self.params(&f.params);
                f.result.iter().for_each(|t| self.ty(t));
                f.triggers.iter().for_each(|t| self.trigger(t));
                self.phase = Phase::Access;
                self.guards(&f.access);
                self.phase = Phase::Guard;
                self.contracts(&f.pre);
                self.phase = Phase::Body;
                f.body.expr().into_iter().for_each(|e| self.expr(e));
                self.phase = Phase::Post;
                self.contracts(&f.post);
                self.phase = Phase::Body;
                f.fails.iter().for_each(|e| self.error(e));
                self.cases(&f.cases);
            }
            DeclRef::Rule(id) => {
                let rule = p.rule(id);
                self.params(&rule.params);
                rule.result.iter().for_each(|t| self.ty(t));
                rule.triggers.iter().for_each(|t| self.trigger(t));
                self.phase = Phase::Access;
                self.guards(&rule.access);
                self.phase = Phase::Guard;
                rule.idempotent.iter().for_each(|e| self.expr(e));
                self.contracts(&rule.pre);
                self.guards(&rule.guards);
                self.phase = Phase::Body;
                rule.entries.iter().flat_map(|n| keys(&n.place)).for_each(|e| self.expr(e));
                rule.body.expr().into_iter().for_each(|e| self.expr(e));
                self.phase = Phase::Post;
                self.contracts(&rule.post);
                self.phase = Phase::Body;
                rule.fails.iter().for_each(|e| self.error(e));
                rule.retry
                    .iter()
                    .filter_map(|r| r.exhausted.as_ref())
                    .for_each(|x| self.to(RefKind::Calls, DeclRef::Rule(x.rule)));
            }
            DeclRef::Test(id) => {
                let t = p.test(id);
                self.params(&t.params);
                self.givens(&t.given);
                self.phase = Phase::Body;
                self.block(&t.body);
                self.cases(&t.cases);
            }
            DeclRef::Law(id) => {
                let l = p.law(id);
                self.params(&l.params);
                self.givens(&l.given);
                self.phase = Phase::Body;
                self.expr(&l.body);
            }
            DeclRef::App(id) => {
                p.app(id).named().into_iter().for_each(|d| self.to(RefKind::Exposes, d));
                self.words(&p.app(id).notes);
            }
            DeclRef::Event(id) => self.params(&p.event(id).params),
            DeclRef::Flow(id) => {
                let f = p.flow(id);
                self.to(RefKind::Uses, DeclRef::Type(f.record));
                // Each edge names two of its variants.
                p.flow_sum(f)
                    .into_iter()
                    .filter(|_| !f.edges.is_empty())
                    .for_each(|t| self.to(RefKind::Uses, DeclRef::Type(t)));
                for e in &f.edges {
                    e.via.iter().for_each(|r| self.to(RefKind::Uses, DeclRef::Rule(*r)));
                    e.by.iter().for_each(|s| self.to(RefKind::Calls, DeclRef::Fn(s.f)));
                }
            }
            DeclRef::Handler(id) => {
                for op in &p.handler(id).ops {
                    op.params.iter().for_each(|x| self.params(x));
                    op.result.iter().for_each(|t| self.ty(t));
                }
            }
            DeclRef::Pretend(id) => {
                let h = p.pretend(id);
                self.to(RefKind::Uses, DeclRef::Handler(h.handler));
                self.params(&h.config);
                self.params(&h.state);
                self.phase = Phase::Body;
                h.arms.iter().flatten().for_each(|a| self.expr(&a.body));
            }
            DeclRef::Note(id) => {
                let n = p.note(id);
                n.params.iter().filter_map(|x| x.ty.declared()).for_each(|t| self.ty(t));
                n.typed_defaults().iter().for_each(|d| self.expr(d.expr));
                match n.meaning {
                    Meaning::Timer(next) => self.to(RefKind::Calls, DeclRef::Fn(next)),
                    Meaning::Data | Meaning::Template | Meaning::Native(_) => {}
                }
            }
            DeclRef::Kind(id) => {
                if let BodyRule::Of(ty) = &p.kind(id).body {
                    self.ty(ty);
                }
                // Its template is no code yet, so its words say what it leans on.
                for n in p.names_in(p.info(r).span) {
                    match n.to {
                        NameTarget::Decl(d) if d != r => self.word(d),
                        NameTarget::Variant(t, _) => self.word(DeclRef::Type(t)),
                        _ => {}
                    }
                }
            }
            DeclRef::Device(id) => self.to(RefKind::Uses, DeclRef::Type(p.device(id).ty)),
        }
    }

    /// A type holds the number that a constant in it gave (`0..<FRAMES`), and no longer which: the words say it.
    fn constants_of_types(&mut self, d: DeclRef) {
        let p = self.p;
        self.phase = Phase::Signature;
        // The text of a use of a kind is of all its parts. Those with its data have the types in it; any other constant
        // of a type is one that the template names, which the kind refers to.
        let of_data: Vec<Span> = match d {
            DeclRef::Type(t) => match &p.ty(t).def {
                TypeDef::Record(fields) => fields.iter().map(|x| x.span).collect(),
                _ => Vec::new(),
            },
            DeclRef::Fn(f) => p.func(f).params.iter().map(|x| x.span).collect(),
            DeclRef::Rule(r) => p.rule(r).params.iter().map(|x| x.span).collect(),
            _ => Vec::new(),
        };
        let text = if p.info(d).origin.is_some() { of_data } else { vec![p.info(d).span] };
        for n in text.into_iter().flat_map(|span| p.names_in(span)) {
            if let NameTarget::Decl(c @ DeclRef::Const(_)) = n.to
                && c != d
                && !self.refs.iter().any(|r| r.to == Target::Decl(c))
            {
                self.to(RefKind::Uses, c);
            }
        }
    }

    fn effect(&mut self, kind: RefKind, e: Effect) {
        self.push(kind, Target::Out);
        self.word(DeclRef::Handler(e.handler));
    }

    /// What the declaration writes in each. A default is the note's to refer to.
    fn words(&mut self, words: &[NoteUse]) {
        for w in words {
            self.word(DeclRef::Note(w.note));
            let params = &self.p.note(w.note).params;
            for a in w.args.iter().filter(|a| a.given) {
                a.value.exprs().into_iter().for_each(|e| self.expr(e));
                let of = params.iter().find(|p| p.name == a.param).map(|p| match &p.ty {
                    NoteTy::List(of) => of,
                    ty => ty,
                });
                if let Some(NoteTy::Choice { ty: Ty::Named(t, _), .. }) = of {
                    self.word_as(RefKind::Constructs, DeclRef::Type(*t));
                }
            }
        }
    }

    /// A word that the program declares. A library's is none of its declarations.
    fn word(&mut self, d: DeclRef) {
        self.word_as(RefKind::Uses, d);
    }

    fn word_as(&mut self, kind: RefKind, d: DeclRef) {
        if !self.p.is_word(d) {
            self.to(kind, d);
        }
    }

    fn trigger(&mut self, t: &Trigger) {
        match t {
            Trigger::Event { event, .. } => self.to(RefKind::Uses, DeclRef::Event(*event)),
            Trigger::Word { word, timer } => {
                self.words(std::slice::from_ref(word));
                if let Some(t) = timer {
                    self.to(RefKind::Calls, DeclRef::Fn(t.next));
                    t.args.iter().for_each(|e| self.expr(e));
                }
            }
        }
    }

    fn givens(&mut self, given: &[Given]) {
        for g in given {
            match g {
                Given::Place { place, value, .. } => {
                    self.place(place, RefKind::Sets);
                    self.expr(value);
                }
                Given::Test { test, .. } => self.to(RefKind::Given, DeclRef::Test(*test)),
                Given::Do { call, .. } => self.expr(call),
                Given::Install { pretend, args, .. } => {
                    self.to(RefKind::Given, DeclRef::Pretend(*pretend));
                    args.iter().flatten().for_each(|a| self.expr(a));
                }
            }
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
            self.labels(&x.labels);
        }
    }

    fn fields(&mut self, fields: &[Field]) {
        for x in fields {
            self.ty(&x.ty);
            x.default.iter().for_each(|e| self.expr(e));
            self.labels(&x.labels);
        }
    }

    fn labels(&mut self, labels: &[Label]) {
        for l in labels {
            match l {
                Label::Pii | Label::Secret => {}
                Label::Readers(grants) => self.grants(grants),
            }
        }
    }

    fn grants(&mut self, grants: &[RowGrant]) {
        for g in grants {
            match g.who {
                Who::Field(_) => {}
                Who::Subject(s) => self.to(RefKind::Calls, DeclRef::Fn(s.f)),
            }
        }
    }

    fn guards(&mut self, guards: &[Guard]) {
        for g in guards {
            self.expr(&g.cond);
            self.failure(&g.error);
        }
    }

    fn contracts(&mut self, contracts: &[Contract]) {
        contracts.iter().for_each(|c| self.expr(&c.cond));
    }

    fn failure(&mut self, f: &Failure) {
        self.error(&f.error);
        f.args.iter().flatten().for_each(|a| self.expr(a));
    }

    fn error(&mut self, e: &ErrorRef) {
        e.ty.iter().for_each(|t| self.to(RefKind::Constructs, DeclRef::Type(*t)));
    }

    fn ty(&mut self, ty: &Ty) {
        match ty {
            Ty::Named(id, _) | Ty::Id(Brand::Type(id)) => self.to(RefKind::Uses, DeclRef::Type(*id)),
            Ty::Trace(set) => self.traces(set),
            _ => {}
        }
        ty.inside().into_iter().for_each(|t| self.ty(t));
        if let Ty::Where(_, claim) = ty {
            self.expr(&self.p.claim(claim.id).expr);
        }
    }

    fn traces(&mut self, set: &TraceSet) {
        set.rules.iter().for_each(|r| self.to(RefKind::Traces, DeclRef::Rule(*r)));
        set.writers.iter().for_each(|s| self.to(RefKind::Traces, DeclRef::State(*s)));
    }

    fn expect(&mut self, e: &Expect) {
        match e {
            Expect::Value(v) => self.expr(v),
            Expect::Fail(f) => self.failure(f),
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
                self.place(place, RefKind::Writes);
            }
            StmtKind::Mutate { place, args, .. } => {
                args.iter().for_each(|a| self.expr(a));
                self.place(place, RefKind::Writes);
            }
            StmtKind::MemberCall { place, name, args } => {
                args.iter().for_each(|a| self.expr(&a.value));
                self.place(place, RefKind::Writes);
                self.members(name);
            }
            StmtKind::Match { scrutinee, arms } => {
                self.expr(scrutinee);
                for a in arms {
                    self.pattern(&a.pattern);
                    self.block(&a.body);
                }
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

    /// `x.name(..)` may be a call of each member with this name: only a type tells which.
    fn members(&mut self, name: &str) {
        self.p.members_named(name).for_each(|d| self.to(RefKind::Calls, d));
    }

    /// A state or a device is set, read or written, and the keys on the way are read.
    fn place(&mut self, place: &Place, how: RefKind) {
        for step in &place.path {
            if let PlaceStep::Index(key) = step {
                self.expr(key);
            }
        }
        match &place.root {
            PlaceRoot::State(s) => self.to(how, DeclRef::State(*s)),
            PlaceRoot::Device(d) => self.to(how, DeclRef::Type(self.p.device(*d).ty)),
            PlaceRoot::Local { .. } => {}
        }
    }

    fn pat_args(&mut self, args: &[PatArg]) {
        args.iter().for_each(|a| self.pattern(&a.pattern));
    }

    fn pattern(&mut self, pat: &Pattern) {
        match pat {
            Pattern::Wild | Pattern::Bind(..) | Pattern::Range { .. } => {}
            Pattern::Value(e) => self.expr(e),
            Pattern::Record { ty, args, .. } => {
                self.to(RefKind::Matches, DeclRef::Type(*ty));
                self.pat_args(args);
            }
            Pattern::Variant { ty, args, .. } => {
                self.to(RefKind::Matches, DeclRef::Type(*ty));
                self.pat_args(args);
            }
            Pattern::Failure { error, args, .. } => {
                error.ty.iter().for_each(|t| self.to(RefKind::Matches, DeclRef::Type(*t)));
                self.pat_args(args);
            }
            Pattern::Tuple(ps, _) => ps.iter().for_each(|x| self.pattern(x)),
            Pattern::Call { rule, args, .. } => {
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
            | ExprKind::Num(_)
            | ExprKind::Lit(_)
            | ExprKind::Generic(_) => {}
            ExprKind::Hole { ty, .. } => ty.iter().for_each(|t| self.ty(t)),
            ExprKind::EffectRead(e) => self.effect(RefKind::Reads, *e),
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
            ExprKind::Call { callee, targs, args } => {
                match callee {
                    Callee::Fn(id) => self.to(RefKind::Calls, DeclRef::Fn(*id)),
                    Callee::Rule(id) => self.to(RefKind::Calls, DeclRef::Rule(*id)),
                    Callee::Record(id) | Callee::Variant(id, _) => self.to(RefKind::Constructs, DeclRef::Type(*id)),
                    Callee::Effect(e) => self.effect(RefKind::Emits, *e),
                    Callee::Id | Callee::Token | Callee::Word(_) | Callee::OnType(..) => {}
                }
                targs.iter().filter_map(TyArg::ty).for_each(|t| self.ty(t));
                args.iter().flatten().for_each(|a| self.expr(a));
            }
            ExprKind::CallValue { callee, args } => {
                self.expr(callee);
                args.iter().for_each(|a| self.expr(a));
            }
            ExprKind::Method { recv, name, args } => {
                self.expr(recv);
                self.members(name);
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
            ExprKind::Is { value, pattern, .. } => {
                self.expr(value);
                self.pattern(pattern);
            }
            ExprKind::Unary(_, x)
            | ExprKind::TryCall(x)
            | ExprKind::Premise(x)
            | ExprKind::ArrayFill(x)
            | ExprKind::Old(x) => self.expr(x),
            ExprKind::Around { x, by } => {
                self.expr(x);
                self.expr(by);
            }
            ExprKind::Emit { event, args } => {
                self.to(RefKind::Emits, DeclRef::Event(*event));
                args.iter().flatten().for_each(|a| self.expr(a));
            }
            ExprKind::Start { task, args } => {
                self.to(RefKind::Calls, DeclRef::Rule(*task));
                args.iter().flatten().for_each(|a| self.expr(a));
            }
            ExprKind::All { branches } => branches.iter().for_each(|b| self.expr(&b.value)),
            ExprKind::Race { branches, timeout } => {
                branches.iter().for_each(|b| self.expr(&b.value));
                timeout.iter().for_each(|x| self.expr(x));
            }
            ExprKind::Liveness { within, pred, .. } => {
                within.iter().for_each(|x| self.expr(x));
                self.expr(pred);
            }
            ExprKind::Borrow { mutable, place } => {
                self.place(place, if *mutable { RefKind::Writes } else { RefKind::Reads });
            }
            ExprKind::Take { how, .. } => match how {
                Take::Move => {}
                Take::Consume(t) => self.to(RefKind::Uses, DeclRef::Type(*t)),
            },
            ExprKind::Mint { ty, value } => {
                self.to(RefKind::Constructs, DeclRef::Type(*ty));
                self.expr(value);
            }
            ExprKind::Atomic { place, op, args, .. } => {
                args.iter().for_each(|a| self.expr(a));
                self.place(place, if *op == AtomicOp::Load { RefKind::Reads } else { RefKind::Writes });
            }
            ExprKind::Device { device, op, value, .. } => {
                value.iter().for_each(|x| self.expr(x));
                let how = match op {
                    DevOp::Read => RefKind::Reads,
                    DevOp::Write => RefKind::Writes,
                };
                self.to(how, DeclRef::Type(self.p.device(*device).ty));
            }
            ExprKind::DeviceWrites(d) => self.to(RefKind::Reads, DeclRef::Type(self.p.device(*d).ty)),
            ExprKind::LiveValues { world, ty } => {
                self.expr(world);
                self.to(RefKind::Uses, DeclRef::Type(*ty));
            }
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
            ExprKind::Fail(f) => self.failure(f),
            ExprKind::Match { scrutinee, arms } => {
                self.expr(scrutinee);
                arms.iter().for_each(|a| self.arm(a));
            }
            ExprKind::Block(b) => self.block(b),
        }
    }
}
