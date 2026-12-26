//! How far each `Int` of a program can go, and with it which arithmetic cannot leave 128 bits: [`mark`] sets `fits` of
//! those operations, and a printer writes them with the plain operator.
//!
//! One pass over each body, in the order it runs. What is known of a value comes from literals, from the declared types of
//! parameters, states, fields and results, which are checked wherever such a value is made or written, and from the
//! conditions that hold where it is used. A loop is read once: what its body writes is forgotten before it. Whatever the
//! pass has no rule for is [`Known::Any`], so a form it does not look into costs an answer, never a wrong one.

mod known;
#[cfg(test)]
mod tests;

use crate::node::*;
use crate::program::*;
use crate::rewrite::{Rewrite, inside};
use crate::{DTy, LTy, Lir, Prim, walk};
use known::{Interval, Known, compared, int_op, of_items};
use spec_lang_ir::{RuleKind, StateId, TypeId};
use std::collections::BTreeMap;

/// How far each `Int` expression goes, by where it stands in the program: good until the program is changed.
#[derive(Debug, Default)]
pub(crate) struct Intervals(BTreeMap<*const Expr, Interval>);

impl Intervals {
    /// `None`: nobody has looked at `e`, or it is no `Int`.
    pub(crate) fn of(&self, e: &Expr) -> Option<Interval> {
        self.0.get(&std::ptr::from_ref(e)).copied()
    }
}

/// Sets `fits` of every arithmetic of the program whose result stays inside 128 bits, and says how far everything goes.
pub(crate) fn mark(lir: &mut Lir) -> Intervals {
    let mut found = Intervals::default();
    run(
        lir,
        Some(&mut |e, now| {
            found.0.entry(std::ptr::from_ref(e)).and_modify(|before| *before = before.or(now)).or_insert(now);
        }),
    );
    found
}

/// Told of each expression that is an `Int`, after its parts, and of where its value is: how others look in.
type Seen<'a> = &'a mut dyn FnMut(&mut Expr, Interval);

fn run(lir: &mut Lir, seen: Option<Seen<'_>>) {
    let types = &lir.types;
    let declared = |d: &DTy| declared(types, d);
    let result = |d: &Option<DTy>| d.as_ref().map_or(Known::Any, declared);
    let mut b = Bounds {
        types,
        states: lir.states.iter().map(|s| declared(&s.check)).collect(),
        consts: vec![Known::Any; lir.consts.len()],
        fns: lir.fns.iter().map(|f| result(&f.result_check)).collect(),
        rules: lir.rules.iter().map(|r| result(&r.result_check)).collect(),
        env: BTreeMap::new(),
        vars: BTreeMap::new(),
        undo: Vec::new(),
        returns: Vec::new(),
        no_states: false,
        seen,
    };
    for (i, c) in lir.consts.iter_mut().enumerate() {
        b.consts[i] = b.body(&mut c.value);
    }
    lir.states.iter_mut().filter_map(|s| s.init.as_mut()).for_each(|e| drop(b.body(e)));
    lir.claims.iter_mut().for_each(|c| drop(b.body(&mut c.body)));
    for f in &mut lir.fns {
        b.params(&mut f.params);
        b.prologue(&mut f.guards, &mut f.pre, &mut f.olds);
        b.code(&mut f.body);
        b.contracts(&mut f.post);
        b.reset();
    }
    for r in &mut lir.rules {
        b.params(&mut r.params);
        r.replay.iter_mut().for_each(|r| drop(b.known(&mut r.key)));
        b.prologue(&mut r.guards, &mut r.pre, &mut r.olds);
        // Between two steps of a task, and in code that is interrupted, others write.
        b.no_states = r.kind == RuleKind::Task || matches!(r.body, Body::Machine(_));
        b.forget_states();
        b.code(&mut r.body);
        b.contracts(&mut r.post);
        b.reset();
    }
    for t in &mut lir.tests {
        givens(&mut b, &mut t.given);
        b.params(&mut t.params);
        b.block(&mut t.body);
        b.reset();
    }
    for l in &mut lir.laws {
        givens(&mut b, &mut l.given);
        b.params(&mut l.params);
        b.known(&mut l.body);
        b.reset();
    }
}

fn givens(b: &mut Bounds<'_, '_>, given: &mut [Given]) {
    for g in given {
        match g {
            Given::Place { value, .. } | Given::Do(value) => drop(b.known(value)),
            // The rule it calls is trusted, and its arguments are of the types of the states.
            Given::Join { .. } => {}
            Given::Test(_) | Given::Install { .. } => {}
        }
    }
}

/// What a declared type says of a value that conforms to it. A record or a sum says it at its fields.
fn declared(types: &[TypeDecl], d: &DTy) -> Known {
    match d {
        DTy::Range { lo, hi, inclusive } => {
            Interval::of(*lo, if *inclusive { *hi } else { hi.saturating_sub(1) }).map_or(Known::Any, Known::Int)
        }
        DTy::Where(t, _) | DTy::Len { of: t, .. } => declared(types, t),
        DTy::Named(t) => match &types[t.index()].def {
            TypeDef::Alias { of } => declared(types, of),
            TypeDef::Record { .. } | TypeDef::Sum { .. } | TypeDef::RuleSet { .. } | TypeDef::Template => Known::Any,
        },
        DTy::Option(t) => Known::option(declared(types, t)),
        DTy::Atomic(t) => declared(types, t),
        DTy::List(t) | DTy::Array(t, _) | DTy::Set(t) => Known::items(declared(types, t)),
        DTy::Map(k, v) => Known::map(declared(types, k), declared(types, v)),
        DTy::Tuple(ts) => Known::tuple(ts.iter().map(|t| declared(types, t)).collect()),
        _ => Known::Any,
    }
}

/// Something with a value that a statement can change or a condition can speak of.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Local(String),
    State(StateId),
}

struct Bounds<'a, 's> {
    types: &'a [TypeDecl],
    states: Vec<Known>,
    /// The constants before the one at hand; [`Known::Any`] for the others.
    consts: Vec<Known>,
    fns: Vec<Known>,
    rules: Vec<Known>,
    /// What is known here beyond the declared type.
    env: BTreeMap<Key, Known>,
    /// The declared type of each `var`: what is left of it when it is forgotten.
    vars: BTreeMap<String, Known>,
    /// What to put back, the last first, where a part that may not run ends; and whether the value itself changed.
    undo: Vec<(Key, Option<Known>, bool)>,
    /// What the blocks around give so far, the innermost last.
    returns: Vec<Known>,
    /// Others write the states between any two statements.
    no_states: bool,
    seen: Option<Seen<'s>>,
}

impl Bounds<'_, '_> {
    // ---- what is known where ----

    fn get(&self, key: &Key) -> Known {
        let known = self.env.get(key);
        match key {
            Key::Local(_) => known.cloned().unwrap_or(Known::Any),
            Key::State(s) => known.unwrap_or(&self.states[s.index()]).clone(),
        }
    }

    /// It has a new value.
    fn set(&mut self, key: Key, known: Known) {
        self.put(key, known, true);
    }

    fn put(&mut self, key: Key, known: Known, written: bool) {
        if self.no_states && matches!(key, Key::State(_)) {
            return;
        }
        let old = self.env.insert(key.clone(), known);
        self.undo.push((key, old, written));
    }

    /// It has any value of its declared type from here on.
    fn forget(&mut self, key: Key) {
        let declared = match &key {
            Key::Local(n) => self.vars.get(n).cloned().unwrap_or(Known::Any),
            Key::State(s) => self.states[s.index()].clone(),
        };
        self.set(key, declared);
    }

    /// Something ran that may write any state.
    fn forget_states(&mut self) {
        self.states_as_declared(true);
    }

    fn states_as_declared(&mut self, written: bool) {
        let known: Vec<StateId> =
            self.env.keys().filter_map(|k| if let Key::State(s) = k { Some(*s) } else { None }).collect();
        for s in known {
            self.put(Key::State(s), self.states[s.index()].clone(), written);
        }
    }

    /// Evaluates a part that may not run, or not to its end: after it, what it wrote is not known, and what it learnt is
    /// not true.
    fn maybe<T>(&mut self, part: impl FnOnce(&mut Self) -> T) -> T {
        let from = self.undo.len();
        let gave = part(self);
        let mut changed = Vec::new();
        while self.undo.len() > from {
            let Some((key, old, written)) = self.undo.pop() else { break };
            match old {
                Some(old) => self.env.insert(key.clone(), old),
                None => self.env.remove(&key),
            };
            changed.extend(written.then_some(key));
        }
        changed.into_iter().for_each(|k| self.forget(k));
        gave
    }

    fn reset(&mut self) {
        self.env.clear();
        self.vars.clear();
        self.undo.clear();
        self.returns.clear();
        self.no_states = false;
    }

    // ---- declarations ----

    /// A body with no scope.
    fn body(&mut self, e: &mut Expr) -> Known {
        let known = self.known(e);
        self.reset();
        known
    }

    /// The defaults first: they are worked out before any argument is checked, so what a parameter is declared as holds
    /// in none of them.
    fn params(&mut self, params: &mut [Param]) {
        params.iter_mut().filter_map(|p| p.default.as_mut()).for_each(|e| drop(self.known(e)));
        for p in params {
            let known = declared(self.types, &p.check);
            self.set(Key::Local(p.name.clone()), known);
        }
    }

    /// The body of a `fn` or a rule. What it leaves in the states is not known: it ends at any of its `return`s.
    fn code(&mut self, body: &mut Body) {
        body.expr_mut().into_iter().for_each(|e| drop(self.known(e)));
        self.forget_states();
    }

    fn prologue(&mut self, guards: &mut [Guard], pre: &mut [Contract], olds: &mut [(String, Expr)]) {
        // `pre` is asked before the clauses of `@guard`, so nothing that they say is known in it.
        let late = guards.iter().position(|g| g.kind == GuardKind::Guard).unwrap_or(guards.len());
        let (first, then) = guards.split_at_mut(late);
        self.guards(first);
        self.contracts(pre);
        self.guards(then);
        for (name, e) in olds {
            let known = self.known(e);
            self.set(Key::Local(name.clone()), known);
        }
    }

    fn guards(&mut self, guards: &mut [Guard]) {
        for g in guards {
            self.known(&mut g.cond);
            self.maybe(|b| g.error.args.iter_mut().for_each(|a| drop(b.known(a))));
            self.assume(&g.cond, true);
        }
    }

    fn contracts(&mut self, all: &mut [Contract]) {
        for c in all {
            self.known(&mut c.cond);
            self.assume(&c.cond, true);
        }
    }

    // ---- expressions ----

    /// Walks an expression; what is known of its value.
    fn known(&mut self, e: &mut Expr) -> Known {
        let known = self.inside(e);
        if let (LTy::Int, Some(seen)) = (&e.ty, &mut self.seen) {
            seen(e, known.interval());
        }
        known
    }

    fn all(&mut self, args: &mut [Expr]) -> Vec<Known> {
        args.iter_mut().map(|a| self.known(a)).collect()
    }

    fn inside(&mut self, e: &mut Expr) -> Known {
        match &mut e.kind {
            ExprKind::Int(n) => Known::Int(Interval::one(*n)),
            ExprKind::Local(n) => self.get(&Key::Local(n.clone())),
            ExprKind::State(s) => self.get(&Key::State(*s)),
            ExprKind::Const(c) => self.consts[c.index()].clone(),
            ExprKind::None => Known::option(Known::Never),
            ExprKind::Some(x) => Known::option(self.known(x)),
            ExprKind::Hole(_) => Known::Never,
            ExprKind::Fail { args, .. } => {
                self.all(args);
                Known::Never
            }
            ExprKind::CallFn { func, args } => {
                args.iter_mut().flatten().for_each(|a| drop(self.known(a)));
                self.applies(args.iter().flatten());
                self.fns[func.index()].clone()
            }
            ExprKind::CallRule { rule, args } => {
                args.iter_mut().flatten().for_each(|a| drop(self.known(a)));
                self.forget_states();
                self.rules[rule.index()].clone()
            }
            ExprKind::Prim { op, args, fits, .. } => {
                let (op, known) = (*op, self.prim(*op, args));
                self.applies(args.iter());
                match int_op(op, &known) {
                    // Of any other type that is stored as a number, nothing is said.
                    Some(_) if e.ty != LTy::Int => Known::Any,
                    Some((result, inside)) => {
                        *fits = inside;
                        Known::Int(result)
                    }
                    None => of_items(op, known),
                }
            }
            ExprKind::Field { recv, ty, index, .. } => {
                self.known(recv);
                self.field(*ty, None, *index)
            }
            ExprKind::VariantField { recv, ty, by_tag, .. } => {
                self.known(recv);
                let of = (0..).zip(by_tag.iter()).filter_map(|(tag, i)| Some((tag, (*i)?)));
                of.map(|(tag, i)| self.field(*ty, Some(tag), i)).reduce(Known::or).unwrap_or(Known::Any)
            }
            ExprKind::If { cond, then, els } => {
                self.known(cond);
                let [a, b] = [(then, true), (els, false)].map(|(part, holds)| {
                    self.maybe(|b| {
                        b.assume(cond, holds);
                        b.known(part)
                    })
                });
                a.or(b)
            }
            ExprKind::Logic { op, left, right } => {
                self.known(left);
                let runs_when = *op != Logic::Or;
                self.maybe(|b| {
                    b.assume(left, runs_when);
                    b.known(right);
                });
                Known::Any
            }
            ExprKind::Compare { first, links } => {
                self.known(first);
                let Some(((_, second), more)) = links.split_first_mut() else { return Known::Any };
                self.known(second);
                self.maybe(|b| more.iter_mut().for_each(|(_, x)| drop(b.known(x))));
                Known::Any
            }
            ExprKind::Else { value, fallback, unwrap } => {
                let value = self.maybe(|b| b.known(value));
                let value = if *unwrap { value.some() } else { value };
                value.or(self.maybe(|b| b.known(fallback)))
            }
            ExprKind::Match { scrutinee, arms } => {
                let of = self.known(scrutinee);
                let values = arms.iter_mut().map(|a| {
                    self.maybe(|b| {
                        b.pattern(&mut a.pat, &of);
                        b.known(&mut a.value)
                    })
                });
                values.reduce(Known::or).unwrap_or(Known::Any)
            }
            ExprKind::Is { value, pat } => {
                let of = self.known(value);
                self.maybe(|b| b.pattern(pat, &of));
                Known::Any
            }
            ExprKind::Block(b) => self.value(b),
            ExprKind::Lambda(l) => {
                self.lambda(l, Vec::new());
                Known::Any
            }
            ExprKind::Tuple(xs) => Known::tuple(self.all(xs)),
            ExprKind::List(xs) | ExprKind::SetOf(xs) => {
                Known::items(self.all(xs).into_iter().reduce(Known::or).unwrap_or(Known::Never))
            }
            ExprKind::MapOf(pairs) => {
                let of = pairs.iter_mut().map(|(k, v)| (self.known(k), self.known(v)));
                let (k, v) = of.reduce(|(a, b), (k, v)| (a.or(k), b.or(v))).unwrap_or((Known::Never, Known::Never));
                Known::map(k, v)
            }
            // A range is known by what is in it.
            ExprKind::Range { lo, hi, inclusive } => {
                let [lo, hi] = [lo, hi].map(|x| self.known(x).interval());
                let hi = if *inclusive { hi.hi } else { hi.hi.saturating_sub(1) };
                Known::items(Interval::of(lo.lo, hi).map_or(Known::Never, Known::Int))
            }
            ExprKind::Project { value, path } => {
                let of = self.known(value);
                self.at(&of, path)
            }
            ExprKind::Look { value, .. } => self.known(value),
            ExprKind::TryCall(x) => {
                self.maybe(|b| b.known(x));
                Known::Any
            }
            ExprKind::All { branches, .. } | ExprKind::Race { branches, .. } => {
                branches.iter_mut().for_each(|x| drop(self.maybe(|b| b.known(x))));
                self.forget_states();
                Known::Any
            }
            ExprKind::Emit { .. }
            | ExprKind::Start { .. }
            | ExprKind::Effect { .. }
            | ExprKind::Engine { .. }
            | ExprKind::CallLambda { .. }
            | ExprKind::Step { .. }
            | ExprKind::Await { .. } => {
                inside(e, self);
                self.forget_states();
                Known::Any
            }
            ExprKind::Unit
            | ExprKind::Bool(_)
            | ExprKind::Float(_)
            | ExprKind::Text(_)
            | ExprKind::Bytes(_)
            | ExprKind::Interp(_)
            | ExprKind::Variant { .. }
            | ExprKind::Construct { .. }
            | ExprKind::EffectRead { .. }
            | ExprKind::WorldState { .. }
            | ExprKind::EventArg { .. }
            | ExprKind::With { .. }
            | ExprKind::Cast(_)
            | ExprKind::Liveness { .. }
            | ExprKind::ToData(_)
            | ExprKind::FromData { .. }
            | ExprKind::Iter { .. } => {
                inside(e, self);
                Known::Any
            }
        }
    }

    /// The arguments of a primitive. A function that it calls with items knows what is known of them.
    fn prim(&mut self, op: Prim, args: &mut [Expr]) -> Vec<Known> {
        let mut known: Vec<Known> = Vec::with_capacity(args.len());
        for a in args {
            let k = match &mut a.kind {
                ExprKind::Lambda(l) => {
                    let item = known.first().map_or(Known::Any, Known::item);
                    let params = if op == Prim::ListFold { vec![Known::Any, item] } else { vec![item] };
                    self.lambda(l, params)
                }
                _ => self.known(a),
            };
            known.push(k);
        }
        known
    }

    /// What it gives. It may run at any time, or never: what it reads of a state is not known, a local is as it was.
    fn lambda(&mut self, l: &mut Lambda, params: Vec<Known>) -> Known {
        self.maybe(|b| {
            b.states_as_declared(false);
            let all = params.into_iter().chain(std::iter::repeat(Known::Any));
            l.params.iter().zip(all).for_each(|((n, _), k)| b.set(Key::Local(n.clone()), k));
            match &mut l.body {
                LambdaBody::Expr(x) => b.known(x),
                LambdaBody::Block(x) => b.value(x),
            }
        })
    }

    /// A function that it was given may have run, and called a rule.
    fn applies<'e>(&mut self, mut args: impl Iterator<Item = &'e Expr>) {
        if args.any(|a| matches!(a.ty, LTy::Func(..))) {
            self.forget_states();
        }
    }

    fn field(&self, ty: TypeId, tag: Option<u32>, index: u32) -> Known {
        let field = match (&self.types[ty.index()].def, tag) {
            (TypeDef::Record { fields }, None) => fields.get(index as usize),
            (TypeDef::Sum { variants }, Some(tag)) => {
                variants.get(tag as usize).and_then(|v| v.fields.get(index as usize))
            }
            _ => None,
        };
        field.map_or(Known::Any, |f| declared(self.types, &f.check))
    }

    /// The part of a value that a pattern reaches.
    fn at(&self, of: &Known, path: &[PathStep]) -> Known {
        path.iter().fold(of.clone(), |of, step| match step {
            PathStep::VariantField { ty, tag, index } => match of {
                Known::Option(x) => *x,
                _ => self.field(*ty, Some(*tag), *index),
            },
            PathStep::Field { ty, index } => self.field(*ty, None, *index),
            PathStep::TupleItem(i) => match of {
                Known::Tuple(xs) => xs.get(*i as usize).cloned().unwrap_or(Known::Any),
                _ => Known::Any,
            },
            PathStep::EventArg { .. } | PathStep::ErrorData(_) => Known::Any,
        })
    }

    fn pattern(&mut self, p: &mut Pat, of: &Known) {
        for s in &mut p.steps {
            match s {
                PatStep::Equals { value, .. } => drop(self.known(value)),
                PatStep::Within { lo, hi, .. } => {
                    self.known(lo);
                    self.known(hi);
                }
                PatStep::Bind { name, path, .. } => {
                    let known = self.at(of, path);
                    self.set(Key::Local(name.clone()), known);
                }
                PatStep::Tag { .. } | PatStep::Event { .. } | PatStep::Error { .. } | PatStep::Never => {}
            }
        }
    }

    // ---- statements ----

    /// A block as a value: what its `return`s give. Each of them leaves the block with what was written until there.
    fn value(&mut self, block: &mut Block) -> Known {
        self.returns.push(Known::Never);
        self.maybe(|b| b.block(block));
        let gives = self.returns.pop().unwrap_or(Known::Any);
        if walk::diverges(&block.stmts) { gives } else { Known::Any }
    }

    fn stmt(&mut self, s: &mut Stmt) {
        match &mut s.kind {
            StmtKind::Let { name, mutable, check, value, .. } => {
                let declared = check.as_ref().map_or(Known::Any, |d| declared(self.types, d));
                let known = self.known(value).and(declared.clone());
                if *mutable {
                    self.vars.insert(name.clone(), declared);
                }
                self.set(Key::Local(name.clone()), known);
            }
            StmtKind::Assign { place, value } => {
                let known = self.known(value);
                self.keys(place);
                let written = place.check.as_ref().map_or(Known::Any, |d| declared(self.types, d));
                if place.path.is_empty() { self.set(root(place), known.and(written)) } else { self.forget(root(place)) }
            }
            StmtKind::Mutate { place, args, was, .. } => {
                self.all(args);
                self.keys(place);
                self.forget(root(place));
                if let Some(was) = was {
                    self.known(&mut was.read);
                    self.set(Key::Local(was.name.clone()), Known::Any);
                }
            }
            StmtKind::Expr(e) => drop(self.known(e)),
            StmtKind::Return(v) => {
                let known = v.as_mut().map_or(Known::Any, |v| self.known(v));
                if let Some(gives) = self.returns.last_mut() {
                    *gives = std::mem::replace(gives, Known::Never).or(known);
                }
            }
            StmtKind::Assert(e) => {
                self.known(e);
                self.assume(e, true);
            }
            StmtKind::For { var, iter, body, .. } => {
                let item = self.known(iter).item();
                self.again(body);
                self.maybe(|b| {
                    b.set(Key::Local(var.clone()), item);
                    b.block(body);
                });
            }
            StmtKind::While { cond, body } => {
                self.again(body);
                walk::assigned(&*cond).into_iter().for_each(|n| self.forget(Key::Local(n)));
                self.known(cond);
                self.maybe(|b| {
                    b.assume(cond, true);
                    b.block(body);
                });
                self.assume(cond, false);
            }
            StmtKind::If { cond, then, els } => {
                self.known(cond);
                self.maybe(|b| {
                    b.assume(cond, true);
                    b.block(then);
                });
                if let Some(els) = els {
                    self.maybe(|b| {
                        b.assume(cond, false);
                        b.block(els);
                    });
                }
                if walk::diverges(&then.stmts) {
                    self.assume(cond, false);
                } else if els.as_ref().is_some_and(|b| walk::diverges(&b.stmts)) {
                    self.assume(cond, true);
                }
            }
            StmtKind::Match { scrutinee, arms } => {
                let of = self.known(scrutinee);
                for a in arms {
                    self.maybe(|b| {
                        b.pattern(&mut a.pat, &of);
                        b.block(&mut a.body);
                    });
                }
            }
            StmtKind::Expect { subject, expect } => {
                self.known(subject);
                match expect {
                    Expected::Value(x) => drop(self.known(x)),
                    Expected::Fail { args, .. } => drop(self.all(args)),
                }
            }
        }
    }

    /// Before a loop: every turn begins with what any turn before it may have left.
    fn again(&mut self, body: &Block) {
        walk::assigned(body).into_iter().for_each(|n| self.forget(Key::Local(n)));
        self.forget_states();
    }

    fn keys(&mut self, p: &mut Place) {
        for s in &mut p.path {
            match s {
                PlaceStep::Field { .. } => {}
                PlaceStep::MapKey(k) | PlaceStep::ListIndex(k) | PlaceStep::ArrayIndex(k) => drop(self.known(k)),
            }
        }
    }

    // ---- conditions ----

    /// Learns from a condition that was evaluated just now and gave `holds`. One that writes says nothing: what it compared
    /// may be another value by now.
    fn assume(&mut self, cond: &Expr, holds: bool) {
        let mut writes = false;
        walk::exprs(cond, &mut |e| writes |= may_write(e));
        if !writes {
            self.learn(cond, holds);
        }
    }

    fn learn(&mut self, cond: &Expr, holds: bool) {
        match &cond.kind {
            ExprKind::Logic { op, left, right } => {
                let (of_left, of_right) = match op {
                    Logic::And if holds => (true, true),
                    Logic::Or if !holds => (false, false),
                    Logic::Implies if !holds => (true, false),
                    _ => return,
                };
                self.learn(left, of_left);
                self.learn(right, of_right);
            }
            ExprKind::Prim { op: Prim::Not, args, .. } => args.iter().for_each(|x| self.learn(x, !holds)),
            ExprKind::Prim { op, args, .. } => {
                if let [a, b] = &args[..] {
                    let (a, b) = if op.is_containment() { (b, a) } else { (a, b) };
                    self.link(a, *op, b, holds);
                }
            }
            ExprKind::Compare { first, links } if holds || links.len() == 1 => {
                let mut left = &**first;
                for (op, right) in links {
                    self.link(left, *op, right, holds);
                    left = right;
                }
            }
            _ => {}
        }
    }

    /// `a op b`, or for a containment `a in b`, is `holds`.
    fn link(&mut self, a: &Expr, op: Prim, b: &Expr, holds: bool) {
        let Some((x, y)) = compared(op, holds, &self.peek(a), &self.peek(b)) else { return };
        for (e, i) in [(a, x), (b, y)] {
            let key = match &e.kind {
                ExprKind::Local(n) => Key::Local(n.clone()),
                ExprKind::State(s) => Key::State(*s),
                _ => continue,
            };
            if e.ty == LTy::Int {
                let known = self.get(&key).and(Known::Int(i));
                self.put(key, known, false);
            }
        }
    }

    /// What is known of a value that a condition compares, without evaluating it again.
    fn peek(&self, e: &Expr) -> Known {
        match &e.kind {
            ExprKind::Int(n) => Known::Int(Interval::one(*n)),
            ExprKind::Local(n) => self.get(&Key::Local(n.clone())),
            ExprKind::State(s) => self.get(&Key::State(*s)),
            ExprKind::Const(c) => self.consts[c.index()].clone(),
            ExprKind::Field { ty, index, .. } => self.field(*ty, None, *index),
            ExprKind::CallFn { func, .. } => self.fns[func.index()].clone(),
            ExprKind::Range { lo, hi, inclusive } => {
                let [lo, hi] = [lo, hi].map(|x| self.peek(x).interval());
                let hi = if *inclusive { hi.hi } else { hi.hi.saturating_sub(1) };
                Known::items(Interval::of(lo.lo, hi).map_or(Known::Never, Known::Int))
            }
            ExprKind::Prim { op, args, .. } => {
                let known: Vec<Known> = args.iter().map(|a| self.peek(a)).collect();
                int_op(*op, &known).map_or(Known::Any, |(i, _)| Known::Int(i))
            }
            _ => Known::Any,
        }
    }
}

impl Rewrite for Bounds<'_, '_> {
    fn expr(&mut self, e: &mut Expr) {
        self.known(e);
    }

    fn block(&mut self, b: &mut Block) {
        b.stmts.iter_mut().for_each(|s| self.stmt(s));
    }
}

fn root(p: &Place) -> Key {
    match &p.root {
        PlaceRoot::State(s) => Key::State(*s),
        PlaceRoot::Local(n) => Key::Local(n.clone()),
    }
}

/// Whether evaluating this node, its parts aside, can write a local or a state.
fn may_write(e: &Expr) -> bool {
    matches!(
        e.kind,
        ExprKind::Block(_)
            | ExprKind::CallRule { .. }
            | ExprKind::CallLambda { .. }
            | ExprKind::Emit { .. }
            | ExprKind::Start { .. }
            | ExprKind::Effect { .. }
            | ExprKind::Engine { .. }
            | ExprKind::Step { .. }
            | ExprKind::Await { .. }
            | ExprKind::All { .. }
            | ExprKind::Race { .. }
    )
}
