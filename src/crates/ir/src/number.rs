//! The one walk that changes expressions, and its first use: a number for every expression of a finished program, so
//! that what is learned about one can be kept beside it by [`ExprId`]. Every other walk is in [`crate::visit`].

use crate::expr::*;
use crate::ids::ExprId;
use crate::program::*;

/// What a walk does with each expression and statement it meets, before it goes on with what is inside: what stands
/// there then.
pub trait Change {
    fn expr(&mut self, _: &mut Expr) {}
    fn stmt(&mut self, _: &mut Stmt) {}
}

/// 0, 1, 2 in the order of the walk.
struct Numbers(u32);

impl Change for Numbers {
    fn expr(&mut self, e: &mut Expr) {
        e.id = ExprId(self.0);
        self.0 += 1;
    }
}

pub(crate) fn number(p: &mut Program) {
    let mut numbers = Numbers(0);
    change(p, &mut numbers);
    p.expr_count = numbers.0;
}

/// Hands every expression and statement of `p` to `by`, in the order of the tables, an outer one before those inside
/// it. A lambda's body is in the table of lambdas, a claim in that of claims.
pub fn change(p: &mut Program, by: &mut dyn Change) {
    let mut n = Walk { by };
    for t in &mut p.types {
        n.info(&mut t.info);
        match &mut t.def {
            TypeDef::Record(fields) => n.fields(fields),
            TypeDef::Sum(variants) => variants.iter_mut().for_each(|v| n.fields(&mut v.fields)),
            TypeDef::Alias(_) | TypeDef::Rules(_) => {}
        }
    }
    for c in &mut p.consts {
        n.info(&mut c.info);
        n.expr(&mut c.value);
    }
    for s in &mut p.states {
        n.info(&mut s.info);
        n.exprs(&mut s.init);
    }
    for f in &mut p.fns {
        n.info(&mut f.info);
        n.params(&mut f.params);
        n.guards(&mut f.access);
        n.contracts(&mut f.pre);
        n.body(&mut f.body);
        n.contracts(&mut f.post);
        n.cases(&mut f.cases);
    }
    for r in &mut p.rules {
        n.info(&mut r.info);
        n.params(&mut r.params);
        n.triggers(&mut r.triggers);
        n.guards(&mut r.access);
        n.exprs(&mut r.idempotent);
        r.entry_moves.iter_mut().for_each(|m| n.place(&mut m.place));
        n.contracts(&mut r.pre);
        n.guards(&mut r.guards);
        r.entries.iter_mut().for_each(|e| n.place(&mut e.place));
        n.body(&mut r.body);
        n.contracts(&mut r.post);
    }
    for t in &mut p.tests {
        n.info(&mut t.info);
        n.params(&mut t.params);
        n.givens(&mut t.given);
        n.cases(&mut t.cases);
        n.block(&mut t.body);
    }
    for l in &mut p.laws {
        n.info(&mut l.info);
        n.params(&mut l.params);
        n.givens(&mut l.given);
        n.expr(&mut l.body);
    }
    for a in &mut p.apps {
        n.info(&mut a.info);
        n.words(&mut a.notes);
    }
    for e in &mut p.events {
        n.info(&mut e.info);
        n.params(&mut e.params);
    }
    p.flows.iter_mut().for_each(|f| n.info(&mut f.info));
    for h in &mut p.handlers {
        n.info(&mut h.info);
        h.ops.iter_mut().filter_map(|o| o.params.as_mut()).for_each(|x| n.params(x));
    }
    for pretend in &mut p.pretends {
        n.info(&mut pretend.info);
        n.params(&mut pretend.config);
        n.params(&mut pretend.state);
        pretend.arms.iter_mut().flatten().for_each(|a| n.expr(&mut a.body));
    }
    for note in &mut p.notes {
        n.info(&mut note.info);
        n.exprs(note.params.iter_mut().filter_map(|x| x.default.as_mut()).flat_map(NoteValue::exprs_mut));
    }
    for sig in p.core.members.sigs.values_mut() {
        sig.params.iter_mut().for_each(|x| n.params(x));
    }
    p.kinds.iter_mut().for_each(|k| n.info(&mut k.info));
    p.devices.iter_mut().for_each(|d| n.info(&mut d.info));
    p.expansions.iter_mut().for_each(|x| n.words(&mut x.notes));
    p.claims.iter_mut().for_each(|c| n.expr(&mut c.expr));
    for l in &mut p.lambdas {
        match &mut l.body {
            LambdaBody::Expr(e) => n.expr(e),
            LambdaBody::Block(b) => n.block(b),
        }
    }
}

struct Walk<'c> {
    by: &'c mut dyn Change,
}

impl Walk<'_> {
    fn expr(&mut self, e: &mut Expr) {
        self.by.expr(e);
        match &mut e.kind {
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
            | ExprKind::Lambda(_)
            | ExprKind::Num(_)
            | ExprKind::Lit(_)
            | ExprKind::Generic(_)
            | ExprKind::Take { .. }
            | ExprKind::DeviceWrites(_) => {}
            ExprKind::Interp(parts) => {
                for part in parts {
                    match part {
                        InterpPart::Lit(_) => {}
                        InterpPart::Expr(x) => self.expr(x),
                    }
                }
            }
            ExprKind::Call { args, .. } | ExprKind::Emit { args, .. } | ExprKind::Start { args, .. } => {
                self.exprs(args.iter_mut());
            }
            ExprKind::CallValue { callee, args } => {
                self.expr(callee);
                self.exprs(args);
            }
            ExprKind::Method { recv, args, .. } => {
                self.expr(recv);
                self.exprs(args.iter_mut().map(|a| &mut a.value));
            }
            ExprKind::Prop { recv, .. } => self.expr(recv),
            ExprKind::Index { recv, key } => self.exprs([&mut **recv, key]),
            ExprKind::With { recv, fields } => {
                self.expr(recv);
                self.exprs(fields.iter_mut().map(|(_, x)| x));
            }
            ExprKind::Is { value, pattern, .. } => {
                self.expr(value);
                self.pattern(pattern);
            }
            ExprKind::Unary(_, x)
            | ExprKind::Quant(x, _)
            | ExprKind::TryCall(x)
            | ExprKind::Premise(x)
            | ExprKind::ArrayFill(x)
            | ExprKind::Old(x)
            | ExprKind::Mint { value: x, .. }
            | ExprKind::LiveValues { world: x, .. } => self.expr(x),
            ExprKind::Around { x, by } => self.exprs([&mut **x, by]),
            ExprKind::All { branches } => self.exprs(branches.iter_mut().map(|b| &mut b.value)),
            ExprKind::Race { branches, timeout } => {
                self.exprs(branches.iter_mut().map(|b| &mut b.value));
                self.exprs(timeout.as_deref_mut());
            }
            ExprKind::Liveness { within, pred, .. } => {
                self.exprs(within.as_deref_mut());
                self.expr(pred);
            }
            ExprKind::Borrow { place, .. } => self.place(place),
            ExprKind::Atomic { place, args, .. } => {
                self.place(place);
                self.exprs(args);
            }
            ExprKind::Device { value, .. } => self.exprs(value.as_deref_mut()),
            ExprKind::Binary(_, l, r) => self.exprs([&mut **l, r]),
            ExprKind::Compare(first, rest) => {
                self.expr(first);
                self.exprs(rest.iter_mut().map(|(_, x)| x));
            }
            ExprKind::Range { lo, hi, .. } => self.exprs([&mut **lo, hi]),
            ExprKind::Tuple(xs) | ExprKind::List(xs) | ExprKind::SetOf(xs) => self.exprs(xs),
            ExprKind::MapOf(pairs) => pairs.iter_mut().for_each(|(k, v)| self.exprs([k, v])),
            ExprKind::If { cond, then, els } => self.exprs([&mut **cond, then, els]),
            ExprKind::Else { value, fallback, .. } => self.exprs([&mut **value, fallback]),
            ExprKind::Fail(f) => self.exprs(f.args.iter_mut()),
            ExprKind::Match { scrutinee, arms } => {
                self.expr(scrutinee);
                for a in arms {
                    self.pattern(&mut a.pattern);
                    self.expr(&mut a.value);
                }
            }
            ExprKind::Block(b) => self.block(b),
        }
    }

    fn exprs<'a>(&mut self, xs: impl IntoIterator<Item = &'a mut Expr>) {
        xs.into_iter().for_each(|x| self.expr(x));
    }

    fn pattern(&mut self, p: &mut Pattern) {
        match p {
            Pattern::Wild | Pattern::Bind(..) | Pattern::Range { .. } => {}
            Pattern::Value(e) => self.expr(e),
            Pattern::Variant { args, .. }
            | Pattern::Record { args, .. }
            | Pattern::Failure { args, .. }
            | Pattern::Call { args, .. } => {
                args.iter_mut().for_each(|a| self.pattern(&mut a.pattern));
            }
            Pattern::Tuple(items, _) => items.iter_mut().for_each(|x| self.pattern(x)),
        }
    }

    fn block(&mut self, b: &mut Block) {
        b.stmts.iter_mut().for_each(|s| self.stmt(s));
    }

    fn stmt(&mut self, s: &mut Stmt) {
        self.by.stmt(s);
        match &mut s.kind {
            StmtKind::Let { value, .. } => self.expr(value),
            StmtKind::Assign { place, value } => {
                self.place(place);
                self.expr(value);
            }
            StmtKind::Mutate { place, args, .. } => {
                self.place(place);
                self.exprs(args);
            }
            StmtKind::MemberCall { place, args, .. } => {
                self.place(place);
                self.exprs(args.iter_mut().map(|a| &mut a.value));
            }
            StmtKind::Match { scrutinee, arms } => {
                self.expr(scrutinee);
                for a in arms {
                    self.pattern(&mut a.pattern);
                    self.block(&mut a.body);
                }
            }
            StmtKind::Expr(e) | StmtKind::Assert(e) => self.expr(e),
            StmtKind::Return(e) => self.exprs(e),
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
                els.iter_mut().for_each(|b| self.block(b));
            }
            StmtKind::Expect { subject, expect } => {
                self.expr(subject);
                self.expect(expect);
            }
        }
    }

    fn place(&mut self, p: &mut Place) {
        for step in &mut p.path {
            match step {
                PlaceStep::Field(_) => {}
                PlaceStep::Index(k) => self.expr(k),
            }
        }
    }

    fn expect(&mut self, e: &mut Expect) {
        match e {
            Expect::Value(v) => self.expr(v),
            Expect::Fail(f) => self.exprs(f.args.iter_mut()),
        }
    }

    fn givens(&mut self, given: &mut [Given]) {
        for g in given {
            match g {
                Given::Place { place, value, .. } => {
                    self.place(place);
                    self.expr(value);
                }
                Given::Test { .. } => {}
                Given::Do { call, .. } => self.expr(call),
                Given::Install { args, .. } => self.exprs(args.iter_mut()),
            }
        }
    }

    fn cases(&mut self, cases: &mut [Case]) {
        for c in cases {
            self.exprs(c.args.iter_mut());
            self.expect(&mut c.expect);
        }
    }

    fn params(&mut self, params: &mut [Param]) {
        for x in params {
            self.exprs(&mut x.default);
            self.labels(&mut x.labels);
        }
    }

    fn fields(&mut self, fields: &mut [Field]) {
        for x in fields {
            self.exprs(&mut x.default);
            self.labels(&mut x.labels);
        }
    }

    /// What the notes on a declaration hold.
    fn info(&mut self, info: &mut DeclInfo) {
        self.labels(&mut info.labels);
        self.words(&mut info.words);
    }

    fn words(&mut self, words: &mut [NoteUse]) {
        self.exprs(words.iter_mut().flat_map(NoteUse::exprs_mut));
    }

    fn triggers(&mut self, triggers: &mut [Trigger]) {
        for t in triggers {
            match t {
                Trigger::Event { .. } => {}
                Trigger::Word { word, timer } => {
                    self.exprs(word.exprs_mut());
                    self.exprs(timer.iter_mut().flat_map(|t| &mut t.args));
                }
            }
        }
    }

    fn labels(&mut self, labels: &mut [Label]) {
        for l in labels {
            match l {
                Label::Tenant(of) => self.exprs(of),
                Label::Pii | Label::Secret | Label::Readers(_) => {}
            }
        }
    }

    fn guards(&mut self, guards: &mut [Guard]) {
        for g in guards {
            self.expr(&mut g.cond);
            self.exprs(g.error.args.iter_mut());
        }
    }

    fn contracts(&mut self, contracts: &mut [Contract]) {
        self.exprs(contracts.iter_mut().map(|c| &mut c.cond));
    }

    fn body(&mut self, b: &mut Body) {
        match b {
            Body::Define(e) | Body::Machine(e) => self.expr(e),
            Body::Declared | Body::Foreign(_) | Body::Native(_) => {}
        }
    }
}
