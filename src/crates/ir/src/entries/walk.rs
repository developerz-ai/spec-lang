//! A rule's body from its first statement to its last, as far as its text says what a key is.

use super::{Answer, Head, Hidden, Key, Named, Step, Term, Write, answer, one_by_one};
use crate::expr::*;
use crate::ids::{DeclRef, FnId, RuleId, StateId};
use crate::laws;
use crate::native::EngineOp;
use crate::program::{Body, Param, Program, TypeDef};
use crate::refs::Refs;
use crate::shape::{open, within};
use crate::ty::Ty;
use crate::visit::walk_expr;
use spec_lang_syntax::Span;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// More ways than this for one key are none that anybody follows.
const WAYS: usize = 8;

/// What is known at one point of the body, and the writes up to it.
pub(super) struct Walk<'p> {
    p: &'p Program,
    refs: Rc<Refs<'p>>,
    rule: RuleId,
    /// Nothing shadows, so a name is there once.
    locals: Vec<(&'p str, Key)>,
    /// These no longer hold what they held before the rule.
    written: BTreeSet<StateId>,
    out: Vec<Write>,
    /// What each called rule writes, in terms of its own parameters.
    called: BTreeMap<RuleId, Vec<Write>>,
}

impl<'p> Walk<'p> {
    pub(super) fn of(p: &'p Program, rule: RuleId) -> Self {
        Walk::within(Rc::new(Refs::of(p)), rule)
    }

    fn within(refs: Rc<Refs<'p>>, rule: RuleId) -> Self {
        let p = refs.p;
        let own = |x: &'p Param| (x.name.as_str(), Key::Seen(vec![Term::Param(x.name)]));
        let locals = p.rule(rule).params.iter().map(own).collect();
        Walk { p, refs, rule, locals, written: BTreeSet::new(), out: Vec::new(), called: BTreeMap::new() }
    }

    pub(super) fn body(mut self) -> Vec<Write> {
        if let Body::Define(e) | Body::Machine(e) = &self.p.rule(self.rule).body {
            self.value(e);
        }
        self.out
    }

    /// Whether nothing was written up to here.
    pub(super) fn is_still(&self) -> bool {
        self.out.is_empty()
    }

    fn block(&mut self, b: &'p Block) {
        let mark = self.locals.len();
        b.stmts.iter().for_each(|s| self.stmt(s));
        self.locals.truncate(mark);
    }

    /// A block that may run again after itself: what it writes is written before its first statement too.
    fn again(&mut self, run: impl Fn(&mut Self)) {
        let (mark, before) = (self.locals.len(), self.out.len());
        run(self);
        self.out.truncate(before);
        self.locals.truncate(mark);
        run(self);
        self.locals.truncate(mark);
    }

    fn stmt(&mut self, s: &'p Stmt) {
        match &s.kind {
            StmtKind::Let { name, mutable, value, .. } => {
                let key = self.value(value);
                self.locals.push((name, if *mutable { Key::Unseen } else { key }));
            }
            StmtKind::Assign { place, value } => {
                self.value(value);
                let path = self.steps(place);
                self.write(place, path);
            }
            StmtKind::Mutate { place, op, args } => {
                let args: Vec<Key> = args.iter().map(|a| self.value(a)).collect();
                let mut path = self.steps(place);
                if is_keyed(self.p, place, *op) {
                    path.extend(args.into_iter().next().map(Step::At));
                }
                self.write(place, path);
            }
            StmtKind::MemberCall { place, args, .. } => {
                args.iter().for_each(|a| drop(self.value(&a.value)));
                self.steps(place);
                // A mistake hides what it calls, so nobody knows which entry that writes.
                if let PlaceRoot::State(state) = place.root {
                    self.written.insert(state);
                }
            }
            StmtKind::Expr(e) | StmtKind::Assert(e) => drop(self.value(e)),
            StmtKind::Return(e) => e.iter().for_each(|e| drop(self.value(e))),
            StmtKind::For { var, iter, body } => {
                let key = self.item(iter);
                self.again(|w| {
                    w.locals.push((var, key.clone()));
                    w.block(body);
                });
            }
            StmtKind::While { cond, body } => self.again(|w| {
                w.value(cond);
                w.block(body);
            }),
            StmtKind::If { cond, then, els } => {
                self.value(cond);
                let before = self.picked(cond);
                self.block(then);
                els.iter().for_each(|b| self.block(b));
                self.locals = before;
            }
            StmtKind::Match { scrutinee, arms } => {
                self.value(scrutinee);
                let before = self.picked(scrutinee);
                arms.iter().for_each(|a| self.block(&a.body));
                self.locals = before;
            }
            StmtKind::Expect { subject, .. } => drop(self.value(subject)),
        }
    }

    /// The locals as they are. From here on a loop over a state's entries that `cond` looks at runs over some of them.
    fn picked(&mut self, cond: &'p Expr) -> Vec<(&'p str, Key)> {
        let before = self.locals.clone();
        let mut asked = BTreeSet::new();
        walk_expr(self.p, cond, &mut |x| {
            if let ExprKind::Local(name) = &x.kind {
                asked.insert(name.as_str());
            }
        });
        for (name, key) in &mut self.locals {
            if matches!(key, Key::Each(_)) && asked.contains(name) {
                *key = Key::Unseen;
            }
        }
        before
    }

    /// What a loop over `iter` gives its variable.
    fn item(&mut self, iter: &'p Expr) -> Key {
        match &iter.kind {
            ExprKind::Prop { recv, name } if name == "keys" => {
                if let ExprKind::State(s) = recv.kind {
                    return Key::Each(s);
                }
            }
            ExprKind::State(s) if matches!(*open(self.p, Cow::Borrowed(&self.p.state(*s).ty)).0, Ty::Set(_)) => {
                return Key::Each(*s);
            }
            ExprKind::List(items) => {
                let items = items.iter().map(|x| self.value(x)).collect();
                return either(items);
            }
            _ => {}
        }
        self.value(iter);
        Key::Unseen
    }

    pub(super) fn steps(&mut self, place: &'p Place) -> Vec<Step> {
        let step = |step: &'p PlaceStep| match step {
            PlaceStep::Field(name) => Step::Field(*name),
            PlaceStep::Index(key) => Step::At(self.value(key)),
        };
        place.path.iter().map(step).collect()
    }

    fn write(&mut self, place: &Place, path: Vec<Step>) {
        if let PlaceRoot::State(state) = place.root {
            self.written.insert(state);
            self.out.push(Write { state, path, at: place.span, through: None, hidden: None });
        }
    }

    /// Runs `e`, and says what it is.
    fn value(&mut self, e: &'p Expr) -> Key {
        let is = |t: Term| Key::Seen(vec![t]);
        match &e.kind {
            ExprKind::Unit => is(Term::Unit),
            ExprKind::Bool(b) => is(Term::Bool(*b)),
            ExprKind::Int(n) => is(Term::Int(*n)),
            ExprKind::Num(n) => is(Term::Num(n.clone())),
            ExprKind::Text(t) => is(Term::Text(t.clone())),
            ExprKind::Lit(l) => is(Term::Lit(l.clone())),
            ExprKind::Variant { ty, tag } => is(Term::Variant(*ty, *tag)),
            ExprKind::Const(c) => is(Term::Const(*c)),
            ExprKind::State(s) if !self.written.contains(s) => is(Term::State(*s)),
            // A name that is not here is bound by a pattern or a lambda.
            ExprKind::Local(name) | ExprKind::Take { name, .. } => {
                self.locals.iter().find(|(n, _)| n == name).map_or(Key::Unseen, |(_, key)| key.clone())
            }
            ExprKind::Call { callee, args, .. } => self.call(e, *callee, args),
            ExprKind::Method { recv, name, args } => {
                let of = std::iter::once(&**recv).chain(args.iter().map(|a| &a.value));
                self.made(Head::Member(*name, args.iter().map(|a| a.name.clone()).collect()), of)
            }
            ExprKind::Prop { recv, name } => self.made(Head::Field(*name), [&**recv]),
            ExprKind::Index { recv, key } => self.made(Head::Index, [&**recv, key]),
            ExprKind::With { recv, fields } => {
                let of = std::iter::once(&**recv).chain(fields.iter().map(|(_, x)| x));
                self.made(Head::With(fields.iter().map(|(name, _)| *name).collect()), of)
            }
            ExprKind::Interp(parts) => {
                let texts = parts.iter().map(|x| if let InterpPart::Lit(t) = x { t.clone() } else { String::new() });
                let head = Head::Interp(texts.collect());
                self.made(head, parts.iter().filter_map(|x| if let InterpPart::Expr(x) = x { Some(x) } else { None }))
            }
            ExprKind::Unary(op, x) => self.made(Head::Unary(*op), [&**x]),
            ExprKind::Binary(op, l, r) => self.made(Head::Binary(*op), [&**l, r]),
            ExprKind::Compare(first, rest) => {
                let head = Head::Compare(rest.iter().map(|(op, _)| *op).collect());
                self.made(head, std::iter::once(&**first).chain(rest.iter().map(|(_, x)| x)))
            }
            ExprKind::Else { value, fallback, .. } => self.made(Head::Else, [&**value, fallback]),
            ExprKind::Tuple(xs) => self.made(Head::Tuple, xs),
            ExprKind::List(xs) => self.made(Head::List, xs),
            ExprKind::SetOf(xs) => self.made(Head::Set, xs),
            ExprKind::If { cond, then, els } => {
                self.value(cond);
                either(vec![self.value(then), self.value(els)])
            }
            ExprKind::Match { scrutinee, arms } => {
                self.value(scrutinee);
                either(arms.iter().map(|a| self.value(&a.value)).collect())
            }
            ExprKind::Fail(f) => {
                f.args.iter().flatten().for_each(|x| drop(self.value(x)));
                Key::Seen(Vec::new())
            }
            ExprKind::Mint { value, .. } => self.value(value),
            ExprKind::Borrow { mutable, place } => {
                let path = self.steps(place);
                if *mutable {
                    self.write(place, path);
                }
                Key::Unseen
            }
            ExprKind::Atomic { place, op, args, .. } => {
                let path = self.steps(place);
                args.iter().for_each(|x| drop(self.value(x)));
                if *op != AtomicOp::Load {
                    self.write(place, path);
                }
                Key::Unseen
            }
            ExprKind::Lambda(id) => {
                let body = &self.p.lambda(*id).body;
                self.again(|w| match body {
                    LambdaBody::Expr(x) => drop(w.value(x)),
                    LambdaBody::Block(b) => w.block(b),
                });
                Key::Unseen
            }
            ExprKind::Block(b) => {
                self.block(b);
                Key::Unseen
            }
            ExprKind::CallValue { callee, args } => self.all(std::iter::once(&**callee).chain(args)),
            ExprKind::Emit { args, .. } | ExprKind::Start { args, .. } => self.all(args.iter().flatten()),
            ExprKind::All { branches } => self.all(branches.iter().map(|b| &b.value)),
            ExprKind::Race { branches, timeout } => {
                self.all(branches.iter().map(|b| &b.value).chain(timeout.as_deref()))
            }
            ExprKind::Liveness { within, pred, .. } => self.all(within.as_deref().into_iter().chain([&**pred])),
            ExprKind::MapOf(pairs) => self.all(pairs.iter().flat_map(|(k, v)| [k, v])),
            ExprKind::Range { lo, hi, .. } => self.all([&**lo, hi]),
            ExprKind::Around { x, by } => self.all([&**x, by]),
            ExprKind::TryCall(x) | ExprKind::ArrayFill(x) | ExprKind::Old(x) | ExprKind::Premise(x) => self.all([&**x]),
            ExprKind::Is { value: x, .. } | ExprKind::LiveValues { world: x, .. } => self.all([&**x]),
            ExprKind::Device { value, .. } => self.all(value.as_deref()),
            ExprKind::State(_)
            | ExprKind::Generic(_)
            | ExprKind::Hole { .. }
            | ExprKind::EffectRead(_)
            | ExprKind::DeviceWrites(_) => Key::Unseen,
        }
    }

    /// Runs `xs`, which nobody follows any further.
    fn all(&mut self, xs: impl IntoIterator<Item = &'p Expr>) -> Key {
        xs.into_iter().for_each(|x| drop(self.value(x)));
        Key::Unseen
    }

    fn made(&mut self, head: Head, args: impl IntoIterator<Item = &'p Expr>) -> Key {
        let args = args.into_iter().map(|x| self.value(x)).collect();
        self.put_together(&head, args)
    }

    fn call(&mut self, e: &'p Expr, callee: Callee, args: &'p Args) -> Key {
        if let Callee::Rule(r) = callee {
            return self.rule(r, args, e.span);
        }
        let omitted = Key::Seen(vec![Term::Omitted]);
        let given = args.iter().map(|a| a.as_ref().map_or_else(|| omitted.clone(), |x| self.value(x))).collect();
        match callee {
            Callee::Effect(op) => match self.p.effect_op(op).and_then(|op| op.native) {
                Some(EngineOp::IdFresh) => Key::Seen(vec![Term::Fresh]),
                _ => Key::Unseen,
            },
            _ => self.put_together(&Head::Call(callee), given),
        }
    }

    /// Whether `head` gives here what it would have given before the rule: no `fn` in it reads what was written since.
    fn stands(&self, head: &Head) -> bool {
        match head {
            Head::Call(Callee::Fn(f)) => self.is_settled(*f),
            Head::Member(name, _) => self.p.members.iter().filter(|((_, n), _)| n == name).all(|(_, d)| match d {
                DeclRef::Fn(f) => self.is_settled(*f),
                _ => false,
            }),
            _ => true,
        }
    }

    /// `head` of each way to pick one term for every argument.
    fn put_together(&self, head: &Head, args: Vec<Key>) -> Key {
        let mut ways: Vec<Vec<Term>> = vec![Vec::new()];
        for arg in args {
            let terms = match arg {
                Key::Seen(terms) => terms,
                Key::Hidden => return Key::Hidden,
                Key::Each(_) | Key::Unseen => return Key::Unseen,
            };
            ways = ways.iter().flat_map(|w| terms.iter().map(|t| [&w[..], std::slice::from_ref(t)].concat())).collect();
            if ways.len() > WAYS {
                return Key::Unseen;
            }
        }
        if !self.stands(head) {
            return Key::Unseen;
        }
        Key::Seen(ways.into_iter().map(|w| Term::made(self.p, head.clone(), w)).collect())
    }

    /// Whether a call of `f` here gives what one before the rule would.
    fn is_settled(&self, f: FnId) -> bool {
        let (mut seen, mut todo, mut settled) = (BTreeSet::from([f]), vec![f], true);
        while let Some(f) = todo.pop() {
            let d = self.p.func(f);
            let Body::Define(body) = &d.body else {
                // One of core gives the same for the same.
                settled &= self.p.is_core(&d.info);
                continue;
            };
            let defaults = d.params.iter().filter_map(|x| x.default.as_ref());
            for e in defaults.chain([body]) {
                walk_expr(self.p, e, &mut |x| match &x.kind {
                    ExprKind::State(s) => settled &= !self.written.contains(s),
                    ExprKind::EffectRead(_) | ExprKind::Call { callee: Callee::Effect(_), .. } => settled = false,
                    ExprKind::Call { callee: Callee::Fn(g), .. } if seen.insert(*g) => todo.push(*g),
                    _ => {}
                });
            }
        }
        settled
    }

    /// `r` writes what it writes, with these arguments for its parameters.
    fn rule(&mut self, r: RuleId, args: &'p Args, at: Span) -> Key {
        let params = &self.p.rule(r).params;
        let mut given: Vec<(&'p str, Key)> = Vec::new();
        for (param, arg) in params.iter().zip(args.iter()) {
            let key = match (arg, &param.default) {
                (Some(x), _) => self.value(x),
                (None, Some(x)) => {
                    // It is written over there, where the names before it are the callee's.
                    let own = std::mem::replace(&mut self.locals, given.clone());
                    let key = self.value(x);
                    self.locals = own;
                    key
                }
                (None, None) => Key::Unseen,
            };
            given.push((&param.name, key));
        }
        for w in self.writes_of(r) {
            let step = |s| match s {
                Step::At(key) => Step::At(self.put_in(&key, &given)),
                field => field,
            };
            let path = w.path.into_iter().map(step).collect();
            let hidden = w.hidden.map(|h| {
                let own = h.rule == r;
                let given = given.iter().filter(|_| own).map(|(name, key)| (name.to_string(), key.clone())).collect();
                Hidden { given, ..h }
            });
            self.out.push(Write { state: w.state, path, at, through: Some(r), hidden });
        }
        self.written.extend(laws::writes(&self.refs, r));
        Key::Unseen
    }

    /// `key` of a called rule, said by its caller.
    fn put_in(&self, key: &Key, given: &[(&str, Key)]) -> Key {
        match key {
            Key::Seen(terms) => either(terms.iter().map(|t| self.term_put_in(t, given)).collect()),
            other => other.clone(),
        }
    }

    fn term_put_in(&self, t: &Term, given: &[(&str, Key)]) -> Key {
        match t {
            Term::Param(name) => given.iter().find(|(n, _)| n == name).map_or(Key::Unseen, |(_, key)| key.clone()),
            Term::State(s) if self.written.contains(s) => Key::Unseen,
            Term::Made(head, args) => {
                self.put_together(head, args.iter().map(|x| self.term_put_in(x, given)).collect())
            }
            other => Key::Seen(vec![other.clone()]),
        }
    }

    /// The writes of a called rule. What it does not see itself, its note bounds; without one nobody does.
    fn writes_of(&mut self, r: RuleId) -> Vec<Write> {
        if let Some(known) = self.called.get(&r) {
            return known.clone();
        }
        let at = self.p.rule(r).info.name_span;
        let writes = if calls(self.p, r).contains(&r) {
            let all = |state| Write { state, path: Vec::new(), at, through: None, hidden: None };
            laws::writes(&self.refs, r).into_iter().map(all).collect()
        } else {
            let mut inside = Walk::within(self.refs.clone(), r);
            inside.called = std::mem::take(&mut self.called);
            if let Body::Define(e) | Body::Machine(e) = &self.p.rule(r).body {
                inside.value(e);
            }
            self.called = std::mem::take(&mut inside.called);
            let mut bounded: Vec<Write> = Vec::new();
            for w in inside.out {
                for w in bound(self.p, r, w) {
                    if !bounded.contains(&w) {
                        bounded.push(w);
                    }
                }
            }
            bounded
        };
        self.called.insert(r, writes.clone());
        writes
    }
}

/// `w` of `r` as its callers know it.
fn bound(p: &Program, r: RuleId, w: Write) -> Vec<Write> {
    let entries = p.rule(r).entries.iter().filter(|n| n.state() == Some(w.state));
    let named: Vec<Vec<Step>> = entries.filter_map(|n: &Named| super::named_path(p, r, n)).collect();
    let is_wide = p.rule(r).entries.iter().all(|n| n.state() != Some(w.state) || p.rule(r).uses.contains(&n.label));
    let paths: Vec<&[Step]> = named.iter().map(|n| &n[..]).collect();
    if !is_wide && answer(&paths, &w) == Answer::Asked {
        return named.into_iter().map(|path| Write { path, ..w.clone() }).collect();
    }
    let is_open = w.path.contains(&Step::At(Key::Unseen)) && p.rule(r).info.uses_span.is_none();
    let hidden = w.hidden.clone().or_else(|| is_open.then(|| Hidden { rule: r, at: w.at, given: Vec::new() }));
    let hide = |s| if let Step::At(Key::Unseen) = s { Step::At(Key::Hidden) } else { s };
    let ways = one_by_one(&w.path).into_iter();
    ways.map(|path| Write { path: path.into_iter().map(hide).collect(), hidden: hidden.clone(), ..w.clone() }).collect()
}

/// Whether the first argument of `op` is the key of what it writes. A list has no entry for what goes in or out: its
/// places move.
pub fn is_keyed(p: &Program, place: &Place, op: MutOp) -> bool {
    let PlaceRoot::State(s) = place.root else { return false };
    let mut ty = Cow::Borrowed(&p.state(s).ty);
    for step in &place.path {
        let of = open(p, ty).0;
        let part = match step {
            PlaceStep::Field(name) => field(p, &of, name),
            PlaceStep::Index(_) => within(&of, Ty::item).map(Cow::into_owned),
        };
        let Some(part) = part else { return false };
        ty = Cow::Owned(part);
    }
    op != MutOp::Push && matches!(*open(p, ty).0, Ty::Map(..) | Ty::Set(_))
}

fn field(p: &Program, of: &Ty, name: &str) -> Option<Ty> {
    let Ty::Named(id, args) = of else { return None };
    let TypeDef::Record(fields) = &p.ty(*id).def else { return None };
    fields.iter().find(|f| f.name == name).map(|f| f.ty.subst(args).into_owned())
}

/// One of `keys`, whichever it is.
fn either(keys: Vec<Key>) -> Key {
    let mut out: Vec<Term> = Vec::new();
    let mut worst = None;
    for key in keys {
        match key {
            Key::Seen(terms) => {
                for t in terms {
                    if !out.contains(&t) {
                        out.push(t);
                    }
                }
            }
            Key::Hidden => worst = Some(Key::Hidden),
            key @ Key::Each(_) if out.is_empty() && worst.is_none() => worst = Some(key),
            Key::Each(_) | Key::Unseen => worst = worst.filter(|w| *w == Key::Hidden).or(Some(Key::Unseen)),
        }
    }
    match worst {
        Some(Key::Each(_)) if !out.is_empty() => Key::Unseen,
        Some(key) => key,
        None if out.len() > WAYS => Key::Unseen,
        None => Key::Seen(out),
    }
}

/// Every rule that a call of `r` calls, not `r` itself unless it comes back to it.
fn calls(p: &Program, r: RuleId) -> BTreeSet<RuleId> {
    let (mut found, mut todo) = (BTreeSet::new(), vec![r]);
    while let Some(r) = todo.pop() {
        if let Body::Define(e) | Body::Machine(e) = &p.rule(r).body {
            walk_expr(p, e, &mut |x| {
                if let ExprKind::Call { callee: Callee::Rule(to), .. } = x.kind
                    && found.insert(to)
                {
                    todo.push(to);
                }
            });
        }
    }
    found
}
