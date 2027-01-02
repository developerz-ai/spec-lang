//! What a program's code can do, worked out once for the printers and the optimiser: per declaration and per
//! expression its failures, stops, states read and written, operations, callees ([`Effects`]); which declared types
//! have a check that can say no; which fields hold their own type; which rules need an undo ([`Commit`]).
//!
//! Declarations call each other in circles, so [`Facts::of`] repeats until nothing changes. A function value called
//! where its lambda is not written stands for every lambda of the program.

pub(crate) mod bounds;
mod commit;
#[cfg(test)]
pub(crate) mod drawn;
mod effects;
mod grown;
mod last;
mod prims;
mod types;

pub use commit::Commit;
pub use effects::{Callee, Effects, any_order};
pub use grown::{Grown, Owner};
pub use last::LastReads;

use crate::node::*;
use crate::prim::Prim;
use crate::program::{Body, Contract, Field, Guard, Lir, Param, TypeDecl, TypeDef};
use crate::ty::{ClaimId, DTy, LTy};
use crate::walk;
use spec_lang_ir::{EngineOp, FnId, HandlerId, RuleId, RuleKind, TypeId};
use std::collections::BTreeSet;

/// The facts of one program. The public tables are indexed by id; an entry is what evaluating the declaration can do:
/// for a `fn` or a rule a call of it, its defaults, checks and guards included.
#[derive(Debug)]
pub struct Facts {
    pub fns: Vec<Effects>,
    pub rules: Vec<Effects>,
    /// Reading the constant for the first time.
    pub consts: Vec<Effects>,
    /// Evaluating the claim's body on a value; its failures are "does not hold" ([`Facts::check`]).
    pub claims: Vec<Effects>,
    /// Per handler, per operation: its pretend in checks, and a library's runtime in an app.
    ops: Vec<Vec<Effects>>,
    /// Calling a function value nothing more is known of.
    applied: Effects,
    /// What a node nobody has looked into may do.
    anything: Effects,
    /// A check of the program makes commits lose (`store.conflict`), so any call of a rule may be one that gives up.
    contended: bool,
    trivial: Vec<bool>,
    boxed: BTreeSet<(TypeId, u32, u32)>,
    types: Vec<TypeFacts>,
    commits: Vec<Commit>,
}

/// `@pre`, `@post`, and what `old(..)` of them is.
struct Contracts<'l> {
    pre: &'l [Contract],
    olds: &'l [(String, Expr)],
    post: &'l [Contract],
}

#[derive(Debug, Default)]
struct TypeFacts {
    /// Checking a value against the type.
    check: Effects,
    /// Per variant (one entry for a record), per field.
    fields: Vec<Vec<FieldFacts>>,
    /// How many variants a sum has, built-in ones too.
    variants: usize,
}

#[derive(Debug, Default)]
struct FieldFacts {
    default: Effects,
    check: Effects,
}

impl Facts {
    pub fn of(lir: &Lir) -> Facts {
        let mut f = Facts {
            fns: vec![Effects::default(); lir.fns.len()],
            rules: vec![Effects::default(); lir.rules.len()],
            consts: vec![Effects::default(); lir.consts.len()],
            claims: vec![Effects::default(); lir.claims.len()],
            ops: lir.handlers.iter().map(|h| vec![Effects::default(); h.ops.len()]).collect(),
            applied: Effects::default(),
            anything: Effects::anything(lir),
            contended: false,
            trivial: types::trivial(lir),
            boxed: types::boxed(lir),
            types: lir.types.iter().map(TypeFacts::of).collect(),
            commits: Vec::new(),
        };
        walk::program_exprs(lir, &mut |e| {
            f.contended |= matches!(e.kind, ExprKind::Engine { op: EngineOp::StoreConflict, .. });
        });
        while f.pass(lir) {}
        f.commits = lir.rules.iter().map(|r| commit::of(&f, r)).collect();
        f
    }

    /// One pass over every declaration; whether something was learned.
    fn pass(&mut self, lir: &Lir) -> bool {
        let mut changed = false;
        let mut set = |old: &mut Effects, new: Effects| {
            changed |= *old != new;
            *old = new;
        };
        for i in 0..lir.types.len() {
            let mut check = match &lir.types[i].def {
                TypeDef::Alias { of } => self.check(of),
                TypeDef::Record { .. } | TypeDef::Sum { .. } | TypeDef::RuleSet { .. } | TypeDef::Template => {
                    Effects::default()
                }
            };
            let fields = types::shapes(lir, TypeId(id32(i)));
            for (v, fields) in fields.into_iter().enumerate() {
                for (k, x) in fields.iter().enumerate() {
                    let of_field = self.check(&x.check);
                    check.add(&of_field);
                    let default = x.default.as_ref().map(|d| self.effects(d)).unwrap_or_default();
                    set(&mut self.types[i].fields[v][k].check, of_field);
                    set(&mut self.types[i].fields[v][k].default, default);
                }
            }
            set(&mut self.types[i].check, check);
        }
        for (i, c) in lir.claims.iter().enumerate() {
            let new = recursive(self.effects(&c.body), Callee::Claim(ClaimId(id32(i))));
            set(&mut self.claims[i], new);
        }
        for (i, c) in lir.consts.iter().enumerate() {
            let new = self.effects(&c.value);
            set(&mut self.consts[i], new);
        }
        for (i, d) in lir.fns.iter().enumerate() {
            let contracts = Contracts { pre: &d.pre, olds: &d.olds, post: &d.post };
            let new = self.callable(&d.params, &d.guards, contracts, &d.body, d.asks());
            set(&mut self.fns[i], recursive(new, Callee::Fn(FnId(id32(i)))));
        }
        for (i, d) in lir.rules.iter().enumerate() {
            let contracts = Contracts { pre: &d.pre, olds: &d.olds, post: &d.post };
            let mut new = self.callable(&d.params, &d.guards, contracts, &d.body, d.asks());
            if d.replay.is_some() || d.kind == RuleKind::Task {
                new.add(&self.anything);
            }
            // A call of a task finds or makes its run first, and that can refuse the key.
            let runs = lir.kernel.iter().flat_map(|k| &k.runs).filter(|run| run.task.index() == i);
            runs.for_each(|run| new.add(&self.rules[run.start.index()]));
            // What it looks up is there, or the kernel is wrong: an `emit` or a start does not fail for it.
            if lir.kernel.as_ref().is_some_and(|k| k.keeps_index(RuleId(id32(i)))) {
                new = Effects { stops: true, ..new.handled() };
            }
            set(&mut self.rules[i], recursive(new, Callee::Rule(RuleId(id32(i)))));
        }
        for (h, handler) in lir.handlers.iter().enumerate() {
            for (k, op) in handler.ops.iter().enumerate() {
                // The library's own runtime may stop on what a pretend never meets: a closed pipe, a full disk.
                let mut new = Effects { stops: true, ..Effects::default() };
                op.params.iter().flatten().for_each(|p| new.add(&self.check(&p.check)));
                let answers = lir.answers(HandlerId(id32(h)));
                let arms = answers.iter().filter_map(|p| p.arms.get(k)).flatten();
                arms.for_each(|arm| new.add(&self.effects(&arm.body)));
                op.fails.iter().for_each(|name| new.fail(name));
                new.ops.insert((HandlerId(id32(h)), id32(k)));
                set(&mut self.ops[h][k], new);
            }
        }
        let mut applied = Effects::default();
        walk::program_exprs(lir, &mut |e| {
            if let ExprKind::Lambda(l) = &e.kind {
                applied.add(&self.body(l));
            }
        });
        set(&mut self.applied, applied);
        changed
    }

    /// A call of a `fn` or a rule: defaults, parameter checks, guards, contracts, the body, the result's check.
    fn callable(
        &self,
        params: &[Param],
        guards: &[Guard],
        contracts: Contracts<'_>,
        body: &Body,
        result: Option<&DTy>,
    ) -> Effects {
        let mut fx = Effects::default();
        for p in params {
            p.default.iter().for_each(|d| fx.add(&self.effects(d)));
            if !p.trusted {
                fx.add(&self.check(&p.check));
            }
        }
        for g in guards {
            fx.add(&self.effects(&g.cond).handled());
            g.error.args.iter().for_each(|a| fx.add(&self.effects(a)));
            fx.raise(&g.error.name, g.error.ty);
            fx.fails_with_data |= !g.error.args.is_empty();
        }
        for c in contracts.pre.iter().chain(contracts.post) {
            fx.add(&self.effects(&c.cond).handled());
            fx.stops = true;
        }
        contracts.olds.iter().for_each(|(_, e)| fx.add(&self.effects(e)));
        match body {
            Body::Expr(e) | Body::Machine(e) => fx.add(&self.effects(e)),
            Body::Template => {}
            // An app stops when the library gives a value of another type.
            Body::Extern(_) => fx.add(&Effects { blocks: true, outside: true, stops: true, ..Effects::default() }),
        }
        result.iter().for_each(|d| fx.add(&self.check(d)));
        fx
    }

    // ---- asking ----

    /// What evaluating `e` can do.
    pub fn expr(&self, e: &Expr) -> Effects {
        with_locals(self.effects(e), walk::locals(e))
    }

    /// What running the block can do.
    pub fn block(&self, b: &Block) -> Effects {
        self.stmts(&b.stmts)
    }

    /// What running the statements, from some point of a block to its end, can do.
    pub fn stmts(&self, list: &[Stmt]) -> Effects {
        with_locals(self.statements(list), walk::locals(list))
    }

    /// What calling the lambda can do. Making one does nothing: [`Facts::expr`] of a lambda reads what it captures.
    pub fn lambda(&self, l: &Lambda) -> Effects {
        self.body(l)
    }

    /// What checking a value against `d` can do: stop, unless [`Facts::check_is_trivial`], and what its claims do.
    pub fn check(&self, d: &DTy) -> Effects {
        let mut fx = Effects::default();
        match d {
            // A value of one of these was made of this type, and a number was held to its size where it was computed.
            DTy::Unit
            | DTy::Bool
            | DTy::Int
            | DTy::Text
            | DTy::Time
            | DTy::Decimal { .. }
            | DTy::Exact
            | DTy::Id(_)
            | DTy::Date
            | DTy::Url
            | DTy::Token
            | DTy::Regex
            | DTy::Float
            | DTy::Bytes
            | DTy::Data
            | DTy::Func(..)
            | DTy::Trace(_)
            | DTy::Unchecked(_) => {}
            DTy::Range { .. } | DTy::Word(_) => fx.stops = true,
            DTy::Qty(t, _) => fx = self.check(t),
            DTy::Between { of: t, .. } | DTy::FloatRange { of: t, .. } | DTy::Len { of: t, .. } => {
                fx = self.check(t);
                fx.stops = true;
            }
            DTy::Where(base, claim) => {
                fx = self.check(base);
                fx.add(&self.claim(*claim));
            }
            DTy::Named(t) => fx = self.types[t.index()].check.clone(),
            DTy::Option(t) | DTy::List(t) | DTy::Array(t, _) | DTy::Atomic(t) | DTy::Set(t) => fx = self.check(t),
            DTy::Map(k, v) => {
                fx = self.check(k);
                fx.add(&self.check(v));
            }
            DTy::Tuple(ts) => ts.iter().for_each(|t| fx.add(&self.check(t))),
        }
        fx
    }

    /// Whether a call looks at the argument of `p`: a value of its [`LTy`] can fail to conform, and the calls do not
    /// show that none does.
    pub fn asks(&self, p: &Param) -> bool {
        !p.trusted && !self.check_is_trivial(&p.check)
    }

    /// Whether every value of the type's [`LTy`] conforms, so nothing needs printing: no range and no claim inside.
    pub fn check_is_trivial(&self, d: &DTy) -> bool {
        types::is_trivial(&self.trivial, d)
    }

    /// Whether a field holds a value of its own type in place, so a target that lays values out inline needs a
    /// pointer there. `tag` is the variant of a sum, `None` for a record.
    pub fn is_boxed(&self, ty: TypeId, tag: Option<u32>, field: u32) -> bool {
        self.boxed.contains(&(ty, tag.unwrap_or(0), field))
    }

    /// What evaluating the declaration can do.
    pub fn callee(&self, c: Callee) -> &Effects {
        match c {
            Callee::Fn(f) => &self.fns[f.index()],
            Callee::Rule(r) => &self.rules[r.index()],
            Callee::Const(k) => &self.consts[k.index()],
            Callee::Claim(k) => &self.claims[k.index()],
        }
    }

    /// Whether evaluating the declaration can evaluate it again before it ends.
    pub fn is_recursive(&self, c: Callee) -> bool {
        self.callee(c).calls.contains(&c)
    }

    /// The rules that evaluating any of `roots` can call, a root that is a rule included.
    pub fn reached_rules(&self, roots: impl IntoIterator<Item = Callee>) -> BTreeSet<RuleId> {
        let rule = |c: &Callee| match c {
            Callee::Rule(r) => Some(*r),
            Callee::Fn(_) | Callee::Const(_) | Callee::Claim(_) => None,
        };
        roots
            .into_iter()
            .flat_map(|c| self.callee(c).calls.iter().filter_map(rule).chain(rule(&c)).collect::<Vec<_>>())
            .collect()
    }

    /// What a call of the rule needs to be all or nothing.
    pub fn commit(&self, r: RuleId) -> Commit {
        self.commits[r.index()]
    }

    // ---- expressions ----

    /// A value that must satisfy the claim: false or a failure stops.
    fn claim(&self, c: ClaimId) -> Effects {
        let mut fx = self.claims[c.index()].clone().handled();
        fx.stops = true;
        fx.calls.insert(Callee::Claim(c));
        fx
    }

    fn body(&self, l: &Lambda) -> Effects {
        match &l.body {
            LambdaBody::Expr(x) => self.effects(x),
            LambdaBody::Block(b) => self.statements(&b.stmts),
        }
    }

    /// Everything `e` can do but for its locals.
    fn effects(&self, e: &Expr) -> Effects {
        let mut fx = Effects::default();
        self.add_effects(e, &mut fx);
        fx
    }

    /// The same, into one set for all of a body: only where failures are handled has a part of it a set of its own.
    fn add_effects(&self, e: &Expr, fx: &mut Effects) {
        match &e.kind {
            ExprKind::Else { value, fallback, unwrap } => {
                let value = self.effects(value);
                let falls_back = *unwrap || value.can_fail();
                fx.add(&value.handled());
                if falls_back {
                    self.add_effects(fallback, fx);
                }
            }
            ExprKind::TryCall(call) => fx.add(&self.effects(call).handled()),
            ExprKind::Block(b) => self.add_statements(&b.stmts, fx),
            _ => walk::operands(e, &mut |x| self.add_effects(x, fx)),
        }
        self.add_own(e, fx);
    }

    /// What the node itself does once the expressions in it have their values.
    fn own(&self, e: &Expr) -> Effects {
        let mut fx = Effects::default();
        self.add_own(e, &mut fx);
        fx
    }

    fn add_own(&self, e: &Expr, fx: &mut Effects) {
        match &e.kind {
            ExprKind::Unit
            | ExprKind::Bool(_)
            | ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Text(_)
            | ExprKind::Bytes(_)
            | ExprKind::Local(_)
            | ExprKind::Variant { .. }
            | ExprKind::Some(_)
            | ExprKind::None
            | ExprKind::Lambda(_)
            | ExprKind::Field { .. }
            | ExprKind::WorldState { .. }
            | ExprKind::Is { .. }
            | ExprKind::If { .. }
            | ExprKind::Logic { .. }
            | ExprKind::Else { .. }
            | ExprKind::TryCall(_)
            | ExprKind::Block(_)
            | ExprKind::Tuple(_)
            | ExprKind::Range { .. } => {}
            ExprKind::Interp(_) => fx.allocates = true,
            ExprKind::List(xs) | ExprKind::SetOf(xs) => fx.allocates |= !xs.is_empty(),
            ExprKind::MapOf(pairs) => fx.allocates |= !pairs.is_empty(),
            ExprKind::Const(c) => self.add_call(Callee::Const(*c), fx),
            ExprKind::State(s) => {
                fx.reads.insert(*s);
            }
            ExprKind::Construct { ty, tag, args } => {
                let fields = self.types[ty.index()].fields.get(tag.unwrap_or(0) as usize);
                for (x, given) in fields.into_iter().flatten().zip(args) {
                    if given.is_none() {
                        fx.add(&x.default);
                    }
                    fx.add(&x.check);
                }
            }
            ExprKind::With { ty, changes, .. } => {
                let fields = self.types[ty.index()].fields.first();
                for (i, _) in changes {
                    fields.and_then(|fs| fs.get(*i as usize)).into_iter().for_each(|x| fx.add(&x.check));
                }
            }
            ExprKind::CallFn { func, .. } => self.add_call(Callee::Fn(*func), fx),
            ExprKind::CallRule { rule, .. } => {
                self.add_call(Callee::Rule(*rule), fx);
                if self.contended {
                    fx.fail("Contended");
                }
            }
            ExprKind::Effect { handler, op, .. } => {
                self.add_op(*handler, *op, fx);
                fx.outside = true;
            }
            ExprKind::EffectRead { handler, op, .. } => self.add_op(*handler, *op, fx),
            ExprKind::Prim { op, args, divides, .. } => {
                // `fx` may hold the same refusal of another expression: this one is taken out of its own.
                let mut own = prims::effects(*op, args.first(), args.get(1..).unwrap_or(&[]));
                if *divides {
                    own.fails.remove("DivByZero");
                }
                fx.add(&own);
                args.iter().filter(|a| matches!(a.ty, LTy::Func(..))).for_each(|a| fx.add(&self.apply(a)));
            }
            // It is a call of a function value also where the value is written in its place.
            ExprKind::CallLambda { callee, .. } => fx.add(&Effects { applies: true, ..self.apply(callee) }),
            ExprKind::VariantField { by_tag, .. } => fx.stops |= by_tag.iter().any(Option::is_none),
            ExprKind::EventArg { by_rule, .. } => fx.stops |= by_rule.iter().any(|(_, i)| i.is_none()),
            ExprKind::Compare { links, .. } => links.iter().for_each(|(op, _)| fx.add(&prims::effects(*op, None, &[]))),
            ExprKind::Fail { name, ty, args } => {
                fx.raise(name, *ty);
                fx.fails_with_data |= !args.is_empty();
            }
            ExprKind::Match { scrutinee, arms } => fx.stops |= !self.covers(&scrutinee.ty, arms),
            ExprKind::Hole(_) => fx.blocks = true,
            ExprKind::Cast(_) => fx.stops |= matches!(e.ty, LTy::Word(_) | LTy::Date),
            ExprKind::Project { .. } => fx.stops = true,
            // It fails as that run ends, which is nobody it calls.
            ExprKind::Await { task, .. } => {
                let run = self.callee(Callee::Rule(*task));
                fx.fails.extend(run.fails.iter().cloned());
                fx.raises.extend(run.raises.iter().cloned());
                fx.add(&self.anything);
            }
            // It gives a value or stops, and names no error.
            ExprKind::Engine { op: EngineOp::IdFresh | EngineOp::RandomInt | EngineOp::RandomToken, .. } => {
                fx.add(&Effects { fails: BTreeSet::new(), fails_with_data: false, ..self.anything.clone() });
            }
            // Not looked into: never too little.
            ExprKind::Emit { .. }
            | ExprKind::Start { .. }
            | ExprKind::Step { .. }
            | ExprKind::Look { .. }
            | ExprKind::All { .. }
            | ExprKind::Race { .. }
            | ExprKind::Engine { .. }
            | ExprKind::Liveness { .. }
            | ExprKind::ToData(_)
            | ExprKind::FromData { .. }
            | ExprKind::Iter { .. } => fx.add(&self.anything),
        }
    }

    fn add_call(&self, c: Callee, fx: &mut Effects) {
        fx.add(self.callee(c));
        fx.calls.insert(c);
    }

    fn add_op(&self, h: HandlerId, op: u32, fx: &mut Effects) {
        self.ops.get(h.index()).and_then(|ops| ops.get(op as usize)).into_iter().for_each(|op| fx.add(op));
    }

    /// A function value called now.
    fn apply(&self, f: &Expr) -> Effects {
        match &f.kind {
            ExprKind::Lambda(l) => self.body(l),
            _ => Effects { applies: true, ..self.applied.clone() },
        }
    }

    fn pat(&self, p: &Pat) -> Effects {
        let mut fx = Effects::default();
        self.add_pat(p, &mut fx);
        fx
    }

    fn add_pat(&self, p: &Pat, fx: &mut Effects) {
        walk::pat_values(p).for_each(|v| self.add_effects(v, fx));
    }

    /// Whether some arm matches whatever the value is: one that only binds, or one per variant, rule or Bool that
    /// tests nothing else. False when it takes more than that to see it.
    fn covers(&self, scrutinee: &LTy, arms: &[Arm]) -> bool {
        let mut tags = BTreeSet::new();
        let mut rules = BTreeSet::new();
        let mut bools = BTreeSet::new();
        for a in arms {
            let mut steps = a.pat.steps.iter();
            let first = steps.next();
            if !steps.all(|s| matches!(s, PatStep::Bind { .. })) {
                continue;
            }
            match first {
                None | Some(PatStep::Bind { .. }) => return true,
                Some(PatStep::Tag { path, ty, tag }) if path.is_empty() => {
                    tags.insert(*tag);
                    if tags.len() == self.types[ty.index()].variants {
                        return true;
                    }
                }
                Some(PatStep::Event { path, rule }) if path.is_empty() => {
                    rules.insert(*rule);
                }
                Some(PatStep::Equals { path, value: Expr { kind: ExprKind::Bool(b), .. } }) if path.is_empty() => {
                    bools.insert(*b);
                }
                Some(
                    PatStep::Tag { .. }
                    | PatStep::Event { .. }
                    | PatStep::Error { .. }
                    | PatStep::Equals { .. }
                    | PatStep::Within { .. }
                    | PatStep::Never,
                ) => {}
            }
        }
        bools.len() == 2 || matches!(scrutinee, LTy::Event(all) if all.iter().all(|r| rules.contains(r)))
    }

    // ---- statements ----

    fn statements(&self, list: &[Stmt]) -> Effects {
        let mut fx = Effects::default();
        self.add_statements(list, &mut fx);
        fx
    }

    fn add_statements(&self, list: &[Stmt], fx: &mut Effects) {
        list.iter().for_each(|s| self.add_stmt(s, fx));
    }

    fn add_stmt(&self, s: &Stmt, fx: &mut Effects) {
        match &s.kind {
            StmtKind::Let { value, check, .. } => {
                self.add_effects(value, fx);
                check.iter().for_each(|c| fx.add(&self.check(c)));
            }
            StmtKind::Assign { place, value } => {
                self.add_effects(value, fx);
                walk::keys(place).for_each(|k| self.add_effects(k, fx));
                fx.add(&self.write(place, None));
            }
            StmtKind::Mutate { place, op, args, .. } => {
                args.iter().chain(walk::keys(place)).for_each(|e| self.add_effects(e, fx));
                fx.add(&self.write(place, Some((*op, args))));
            }
            StmtKind::Expr(e) => self.add_effects(e, fx),
            StmtKind::Return(v) => v.iter().for_each(|e| self.add_effects(e, fx)),
            StmtKind::Assert(e) => {
                self.add_effects(e, fx);
                fx.stops = true;
            }
            StmtKind::For { iter, body, .. } => {
                self.add_effects(iter, fx);
                self.add_statements(&body.stmts, fx);
            }
            StmtKind::While { cond, body } => {
                self.add_effects(cond, fx);
                self.add_statements(&body.stmts, fx);
                fx.stops = true;
            }
            StmtKind::If { cond, then, els } => {
                self.add_effects(cond, fx);
                [then].into_iter().chain(els).for_each(|b| self.add_statements(&b.stmts, fx));
            }
            StmtKind::Match { scrutinee, arms } => {
                self.add_effects(scrutinee, fx);
                for a in arms {
                    self.add_pat(&a.pat, fx);
                    self.add_statements(&a.body.stmts, fx);
                }
            }
            StmtKind::Expect { subject, expect } => {
                fx.add(&self.effects(subject).handled());
                match expect {
                    Expected::Value(x) => self.add_effects(x, fx),
                    Expected::Fail { args, .. } => args.iter().for_each(|a| self.add_effects(a, fx)),
                }
                fx.stops = true;
            }
        }
    }

    /// A write to a place, its keys and value evaluated; `change` for an operation on the value it holds.
    fn write(&self, p: &Place, change: Option<(Prim, &[Expr])>) -> Effects {
        let mut fx = Effects::default();
        if let Some((op, args)) = change {
            fx.add(&prims::effects(op, None, args));
        }
        match &p.root {
            PlaceRoot::State(s) => {
                fx.writes.insert(*s);
                if change.is_some() || !p.path.is_empty() {
                    fx.reads.insert(*s);
                }
            }
            PlaceRoot::Local(_) => {}
        }
        for (i, step) in p.path.iter().enumerate() {
            match step {
                PlaceStep::Field { .. } => {}
                // An assignment adds the key it ends in; anything else must be there.
                PlaceStep::MapKey(_) if change.is_none() && i + 1 == p.path.len() => {}
                PlaceStep::MapKey(_) | PlaceStep::ListIndex(_) => fx.fail("Missing"),
                PlaceStep::ArrayIndex(_) => fx.stops = true,
            }
        }
        p.asks().into_iter().chain(&p.key).for_each(|d| fx.add(&self.check(d)));
        p.around.iter().for_each(|(_, c)| fx.add(&self.claim(*c)));
        fx
    }
}

impl TypeFacts {
    fn of(d: &TypeDecl) -> TypeFacts {
        let blank = |fields: &[Field]| fields.iter().map(|_| FieldFacts::default()).collect();
        let (fields, variants) = match &d.def {
            TypeDef::Record { fields } => (vec![blank(fields)], 0),
            TypeDef::Sum { variants } => {
                (variants.iter().map(|v| blank(&v.fields)).collect::<Vec<Vec<_>>>(), variants.len())
            }
            TypeDef::Alias { .. } | TypeDef::RuleSet { .. } | TypeDef::Template => (Vec::new(), 0),
        };
        TypeFacts { check: Effects::default(), fields, variants }
    }
}

/// A declaration that reaches itself may never end.
fn recursive(mut fx: Effects, own: Callee) -> Effects {
    fx.stops |= fx.calls.contains(&own);
    fx
}

fn with_locals(mut fx: Effects, l: walk::Locals) -> Effects {
    fx.locals_read = l.read;
    fx.locals_written = l.written;
    fx
}

fn id32(i: usize) -> u32 {
    u32::try_from(i).unwrap_or(u32::MAX)
}
