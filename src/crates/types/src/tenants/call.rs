//! What is known of a call, from what is known of the body that runs.

use super::body::Walk;
use super::branch::{Stand, Writes};
use super::flow::{Apart, Each, Flow, Truths, Val, Whose, Why};
use super::place::{Need, Sink};
use super::say::Mend;
use super::term::{Fact, Moment, Term};
use crate::ty::erase;
use spec_lang_ir::{
    Args, Callee, DeclRef, EngineOp, EventId, Expr, ExprKind, Field, FnId, Mode, NameTarget, OnType, Param, Program,
    RuleId, StateId, TyArg, TypeDef,
};
use spec_lang_syntax::Span;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// What is known of a `fn` or a rule, whoever calls it: its terms are of its parameters and of the world as it begins.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Known {
    /// What decides whether it fails, and what is in its errors.
    pub(super) ends: Flow,
    /// What decides whether the run stops in it, for a contract or a claim that does not hold.
    pub(super) stops: Flow,
    /// Where it puts what it is given.
    pub(super) needs: BTreeMap<Need, Flow>,
    /// What it leaves in each parameter.
    pub(super) left: Vec<Flow>,
    /// What each parameter is where it is not given.
    pub(super) defaults: Vec<Flow>,
    pub(super) writes: Writes,
    /// The states it reads.
    pub(super) reads: BTreeSet<StateId>,
    /// Two calls in one world may differ: it asks the clock or chance.
    pub(super) varies: bool,
    pub(super) value: Val,
}

impl Known {
    /// What was known before stays, and what it no longer knows it does not.
    pub(super) fn add(&mut self, before: &Known) {
        self.ends.add(before.ends.clone());
        self.stops.add(before.stops.clone());
        for (need, flow) in &before.needs {
            self.needs.entry(need.clone()).or_default().add(flow.clone());
        }
        let both = |now: &mut Vec<Flow>, before: &[Flow]| {
            now.iter_mut().zip(before).for_each(|(now, before)| now.add(before.clone()));
        };
        both(&mut self.left, &before.left);
        both(&mut self.defaults, &before.defaults);
        self.writes.add(&before.writes);
        self.reads.extend(&before.reads);
        self.varies |= before.varies;
        self.value = std::mem::take(&mut self.value).or(before.value.clone());
    }

    /// The body gives `v` where it ends.
    pub(super) fn gives(&mut self, stand: &Stand<'_>, v: Val) {
        let said = |t: &Term| Some(stand.facts.name(t)).filter(|t| !t.is_since(1));
        let kept = |all: &[Fact]| -> Vec<Fact> { all.iter().filter(|f| !f.is_since(1)).cloned().collect() };
        // A place that was written since holds something else.
        let is_old = !self.writes.is_none();
        let each = v.each.as_ref().map(|e| {
            let from = e.from.filter(|(_, last, _)| *last == 0 && !is_old);
            Rc::new(Each { from, known: kept(&e.known), ..(**e).clone() })
        });
        self.value = Val {
            flow: stand.facts.closed(v.flow, 1).without_under(),
            apart: v.apart.map(|a| Apart { whose: stand.facts.outside(a.whose, 1), ..a }),
            each,
            term: v.term.as_ref().and_then(said).filter(|t| !(is_old && t.is_of_a_place())),
            fields: v.fields.iter().filter_map(|(i, t)| Some((*i, said(t)?))).collect(),
            truths: Rc::new(Truths { yes: kept(&v.truths.yes), no: kept(&v.truths.no) }),
            ..Val::default()
        };
    }
}

/// By what somebody learns that a call came to nothing.
const REFUSED: &str = "whether the call is refused";

impl<'p> Walk<'_, 'p> {
    /// `flow` as a caller can say it. That `by` is in `orgs_of(by)` is known here, and not where it is called.
    pub(super) fn exported(&self, flow: Flow) -> Flow {
        let facts = &self.stand.facts;
        let flow = flow.each(|group, whose| {
            let set = if let Whose::One(t) = &whose { facts.set_of_theirs(group, t) } else { None };
            Some(set.map_or(whose.clone(), |set| Whose::In(set.clone())))
        });
        facts.closed(flow, 1)
    }

    /// `t` of a declaration that is called with `args`, as it is here.
    fn term_of(&self, t: &Term, args: &[Val]) -> Option<Term> {
        let now = self.now();
        let log = &self.stand.log;
        let here = t.replaced(&|t| {
            Some(match t {
                Term::Param(i) => args.get(*i as usize).and_then(|v| v.term.clone()),
                Term::Field(of, ty, i, _) => match &**of {
                    Term::Param(n) => args.get(*n as usize).and_then(|v| self.field(v, *ty, *i)),
                    of => {
                        let at = if of.is_of_a_place() { log.field_at(*ty, *i, now) } else { 0 };
                        self.term_of(of, args).map(|of| Term::Field(Rc::new(of), *ty, *i, at))
                    }
                },
                Term::Row(s, _, key) => {
                    self.term_of(key, args).map(|key| Term::Row(*s, log.entries_at(*s, now), Rc::new(key)))
                }
                Term::Whole(s, _) => Some(Term::Whole(*s, log.entries_at(*s, now))),
                Term::Call(f, _, of) => {
                    let of: Option<Vec<Term>> = of.iter().map(|t| self.term_of(t, args)).collect();
                    of.map(|of| Term::Call(*f, self.as_of(*f), of))
                }
                Term::Const(_) | Term::Local(_) | Term::Item => return None,
            })
        });
        here.filter(|t| !t.is_too_large())
    }

    fn flow_of(&self, flow: Flow, args: &[Val], given: &[Flow], under: &Flow) -> Flow {
        flow.each(|_, whose| Some(self.whose_of(&whose, args))).called(given, under)
    }

    fn whose_of(&self, whose: &Whose, args: &[Val]) -> Whose {
        match whose {
            Whose::Any => Whose::Any,
            Whose::One(t) => self.term_of(t, args).map_or(Whose::Any, |t| self.stand.facts.whose(&t)),
            Whose::In(t) => self.term_of(t, args).map_or(Whose::Any, Whose::In),
        }
    }

    /// What a call of `d` with `args` gives and does; `None` stands for a parameter that takes its default.
    pub(super) fn run_of(&mut self, d: DeclRef, args: Vec<Option<Val>>, at: Span) -> Val {
        let known = self.pass.known.get(&d).cloned();
        // One that is still to be read calls this one.
        let varies = known.as_ref().is_none_or(|k| k.varies);
        let known = known.unwrap_or_default();
        self.known.varies |= known.varies;
        self.known.reads.extend(&known.reads);
        let name = &self.pass.p.info(d).name;
        let under = self.total();
        let mut vals: Vec<Val> = Vec::new();
        for (i, arg) in args.into_iter().enumerate() {
            let v = match arg {
                Some(v) => self.stepped(v, at, &format!("`{name}` gets it")),
                None => {
                    let given: Vec<Flow> = vals.iter().map(Val::all).collect();
                    let flow = known.defaults.get(i).cloned().unwrap_or_default();
                    Val::of(self.flow_of(flow, &vals, &given, &under))
                }
            };
            vals.push(v);
        }
        let given: Vec<Flow> = vals.iter().map(Val::all).collect();
        self.gives_to(d, &given);
        let step = |w: &mut Self, flow: Flow, how: &str| flow.step(&mut w.pass.steps, at, || format!("`{name}` {how}"));
        let ends = self.flow_of(known.ends.clone(), &vals, &given, &Flow::default());
        let ends = step(self, ends, "fails or not");
        let mut stops = self.flow_of(known.stops.clone(), &vals, &given, &Flow::default());
        let mut may_stop = !known.stops.is_empty();
        for (_, v) in self.params_of(d).iter().zip(&vals).filter(|(x, v)| self.may_be_none(v, &x.ty)) {
            stops.add(v.all());
            may_stop = true;
        }
        let stops = step(self, stops, "stops the run or not");
        let result = self.flow_of(known.value.flow.clone(), &vals, &given, &Flow::default());
        let result = step(self, result, "gives what it made of it");
        let value = self.value_of_call(&known.value, &vals, at).with(result);
        let value = match (d, vals.iter().map(|v| v.term.clone()).collect::<Option<Vec<_>>>()) {
            (DeclRef::Fn(f), Some(args)) if !varies && (value.term.is_none() || self.says_theirs(f)) => {
                Val { term: Some(Term::Call(f, self.as_of(f), args)), ..value }
            }
            _ => value,
        };
        // Whether it ends hangs on no row, so it can be asked before one is looked at.
        let is_apart = matches!(d, DeclRef::Fn(_))
            && [&stops, &ends].into_iter().chain(&given).all(|flow| flow.rows().next().is_none());
        let what = if is_apart { format!("whether `{name}` comes to an end") } else { REFUSED.to_string() };
        let said = self.pass.errors.len();
        // Whatever can fail hangs at least on that it is called.
        if may_stop {
            self.stop(stops, at, &what);
        }
        if !known.ends.is_empty() {
            self.halt(ends, at, &what);
        }
        let unanswered = format!("`{name}` is not known to give an answer each time");
        if let (true, Some(d)) = (is_apart, self.pass.errors.get_mut(said))
            && !d.notes.iter().any(|note| note.starts_with(&unanswered))
        {
            // Before the rows there is nothing that is named beside them.
            let how = if is_bound_beside(self.pass.p, at) {
                String::new()
            } else {
                format!(", `let found = {};`", self.pass.p.snippet(at))
            };
            d.notes.push(format!(
                "{unanswered}, and is asked where a row is: that it gave none says that there is one. Ask it before the \
                 rows{how}"
            ));
        }
        let mut needs: Vec<(Need, Flow)> = known.needs.iter().map(|(n, f)| (n.clone(), f.clone())).collect();
        // One is said for each call: which one does not hang on where in the text the callee stands.
        needs.sort_by(|(a, _), (b, _)| a.what.cmp(&b.what));
        for (need, flow) in needs {
            let flow = self.flow_of(flow, &vals, &given, &under);
            let sink = match &need.sink {
                Sink::Tenant(group, whose) => Sink::Tenant(*group, whose.as_ref().and_then(|t| self.term_of(t, &vals))),
                other => other.clone(),
            };
            let flow = step(self, flow, "puts it there");
            self.put(flow, &sink, at, &need.what);
        }
        let mut writes = known.writes.clone();
        writes.all |= self.is_task;
        self.write_down(&writes);
        value
    }

    /// Since when `f` gives what it gives now: the last write to what it reads.
    pub(super) fn as_of(&self, f: FnId) -> Moment {
        let known = self.pass.known.get(&DeclRef::Fn(f));
        let reads = known.map(|k| k.reads.clone()).unwrap_or_default();
        let types = reads.iter().flat_map(|s| &self.pass.held[s.index()]).copied().collect();
        self.stand.log.last_to(&reads, &types)
    }

    /// Whether `f` is the `of:` of a `@tenant`: a call of it is called what it is there.
    fn says_theirs(&self, f: FnId) -> bool {
        self.pass.groups.iter().any(|g| g.theirs == Some(f))
    }

    /// What is known of `v`, which the call at `at` gives, but for what it is made of beside its rows.
    fn value_of_call(&mut self, v: &Val, args: &[Val], at: Span) -> Val {
        let apart = v.apart.as_ref().map(|a| {
            let path = Some(self.pass.steps.add(a.why.path, at, || "it is given here".into()));
            let each = v.each.as_ref().and_then(|e| Some((e.items, e.ty, e.from?.0)));
            let mend = each.map(|(items, ty, s)| Rc::new(Mend::behind(self.decl, s, ty, items, at)));
            Apart { group: a.group, whose: self.whose_of(&a.whose, args), why: Why { ty: a.why.ty, path, mend } }
        });
        let now = self.now();
        let facts = |all: &[Fact]| -> Vec<Fact> {
            let one = |f: &Fact| match f {
                Fact::Same(a, b) => Some(Fact::Same(self.term_of(a, args)?, self.term_of(b, args)?)),
                Fact::Within(a, b) => Some(Fact::Within(self.term_of(a, args)?, self.term_of(b, args)?)),
            };
            all.iter().filter_map(one).collect()
        };
        let each = v.each.as_ref().map(|e| {
            let from = e.from.map(|(s, ..)| (s, self.stand.log.entries_at(s, now), now));
            Rc::new(Each { from, known: facts(&e.known), ..(**e).clone() })
        });
        Val {
            apart,
            each,
            term: v.term.as_ref().and_then(|t| self.term_of(t, args)),
            at: now,
            fields: v.fields.iter().filter_map(|(i, t)| Some((*i, self.term_of(t, args)?))).collect(),
            truths: Rc::new(Truths { yes: facts(&v.truths.yes), no: facts(&v.truths.no) }),
            ..Val::default()
        }
    }

    /// The groups whose rows `flow` may be made of, in any call of this body.
    pub(super) fn groups_of(&self, flow: &Flow) -> BTreeSet<super::Group> {
        let mut out: BTreeSet<_> = flow.rows().map(|(g, ..)| g).collect();
        let (params, under) = flow.names(self.params().len());
        let slots = params.into_iter().chain(under.then_some(usize::MAX));
        slots.filter_map(|i| self.pass.given.get(&(self.decl, i))).for_each(|more| out.extend(more));
        out
    }

    pub(super) fn params(&self) -> &'p [Param] {
        self.params_of(self.decl)
    }

    fn params_of(&self, d: DeclRef) -> &'p [Param] {
        let p = self.pass.p;
        match d {
            DeclRef::Fn(f) => &p.func(f).params,
            DeclRef::Rule(r) => &p.rule(r).params,
            _ => &[],
        }
    }

    fn gives_to(&mut self, d: DeclRef, given: &[Flow]) {
        let under = self.total();
        for (i, flow) in given.iter().enumerate().chain([(usize::MAX, &under)]) {
            let groups = self.groups_of(flow);
            if !groups.is_empty() {
                let known = self.pass.given.entry((d, i)).or_default();
                let before = known.len();
                known.extend(groups);
                self.pass.changed |= known.len() != before;
            }
        }
    }

    pub(super) fn call(&mut self, callee: Callee, targs: &'p [TyArg], args: &'p Args, at: Span) -> Val {
        let p = self.pass.p;
        match callee {
            Callee::Fn(f) => {
                let d = p.func(f);
                if p.is_core(&d.info) {
                    self.known.varies = true;
                    return Val::of(self.all(args.iter().flatten()));
                }
                let vals: Vec<Option<Val>> = args.iter().map(|a| a.as_ref().map(|x| self.expr(x))).collect();
                self.held_to(&d.params, targs, &vals, at);
                self.run_of(DeclRef::Fn(f), vals, at)
            }
            Callee::Rule(r) => {
                let d = p.rule(r);
                let vals: Vec<Option<Val>> = args.iter().map(|a| a.as_ref().map(|x| self.expr(x))).collect();
                if p.is_core(&d.info) {
                    // `crash()`, and what else a test does to a run.
                    self.stop(Flow::default(), at, "whether it comes back");
                    return Val::default();
                }
                self.held_to(&d.params, targs, &vals, at);
                if self.asks.iter().any(|a| a.at == at && a.through == Some(r)) {
                    let given = vals.iter().flatten().fold(Flow::default(), |out, v| out.join(v.all()));
                    self.stop(given, at, "whether its `@uses` names the entry");
                }
                let lent = self.left_by(r, &vals);
                let v = self.run_of(DeclRef::Rule(r), vals, at);
                for (i, flow) in lent {
                    if let Some(Expr { kind: ExprKind::Borrow { place, .. }, span, .. }) =
                        args.get(i).and_then(Option::as_ref)
                    {
                        self.write(place, Val::of(flow), *span, false);
                    }
                }
                v
            }
            Callee::Record(t) => {
                let TypeDef::Record(fields) = &p.ty(t).def else { return Val::of(self.all(args.iter().flatten())) };
                let mut out = Val { at: self.now(), ..Val::default() };
                for (i, v) in (0..).zip(self.built(fields, targs, args)) {
                    out.flow.add(v.all());
                    if let Some(term) = v.term {
                        out.fields.insert(i, term);
                    }
                }
                out
            }
            Callee::Variant(t, tag) if t == p.option_type && tag == 0 => {
                let Some(x) = args.first().and_then(Option::as_ref) else { return Val::default() };
                let v = self.expr(x);
                Val { inside: Some(Rc::new(v.clone())), ..Val::of(v.all()) }
            }
            Callee::Effect(op) => {
                let flow = self.all(args.iter().flatten());
                self.known.varies = true;
                if !args.is_empty() {
                    self.stop(flow.clone(), at, "whether it is answered");
                    self.halt(flow.clone(), at, "whether it is answered");
                }
                if !p.is_core(&p.handler(op.handler).info) {
                    let what = format!("`{}`, which leaves the program", p.effect_name(op));
                    self.put(flow.clone().join(self.total()), &Sink::nobodys(), at, &what);
                }
                if self.is_task {
                    self.write_down(&Writes { all: true, ..Writes::default() });
                }
                if p.handler(op.handler).ops[op.op as usize].native == Some(EngineOp::IdFresh) {
                    let name = self.fresh();
                    self.unused.insert(name);
                    return Val { term: Some(Term::Local(name)), ..Val::default() };
                }
                Val::of(flow)
            }
            Callee::Variant(t, tag) => {
                let TypeDef::Sum(variants) = &p.ty(t).def else { return Val::of(self.all(args.iter().flatten())) };
                let fields = variants.get(tag as usize).map_or(&[][..], |v| &v.fields);
                let vals = self.built(fields, targs, args);
                Val::of(vals.iter().fold(Flow::default(), |out, v| out.join(v.all())))
            }
            Callee::Word(w) => {
                let flow = self.all(args.iter().flatten());
                self.stop(flow.clone(), at, &format!("whether it is a `{}`", w.name()));
                Val::of(flow)
            }
            Callee::OnType(_, op) => {
                let flow = self.all(args.iter().flatten());
                if op == OnType::OfBytes {
                    self.halt(flow.clone(), at, "whether it is one");
                }
                Val::of(flow)
            }
            Callee::Id | Callee::Token => Val::of(self.all(args.iter().flatten())),
        }
    }

    /// Each of `args` is what its parameter asks for with the types that the call writes.
    fn held_to(&mut self, params: &'p [Param], targs: &'p [TyArg], args: &[Option<Val>], at: Span) {
        if targs.is_empty() {
            return;
        }
        for (x, v) in params.iter().zip(args) {
            if let Some(v) = v {
                self.enters(v, &x.ty.subst(targs), at);
            }
        }
    }

    /// The fields of what is built with `args`: one that is not given is its default.
    pub(super) fn built(&mut self, fields: &'p [Field], targs: &'p [TyArg], args: &'p Args) -> Vec<Val> {
        let mut out = Vec::new();
        for (i, x) in fields.iter().enumerate() {
            let given = args.get(i).and_then(Option::as_ref).or(x.default.as_ref());
            let v = given.map_or_else(Val::default, |a| self.expr(a));
            self.enters(&v, &x.ty.subst(targs), given.map_or(x.span, |a| a.span));
            out.push(v);
        }
        out
    }

    /// What `r` leaves in each place it is lent.
    fn left_by(&mut self, r: RuleId, vals: &[Option<Val>]) -> Vec<(usize, Flow)> {
        let Some(known) = self.pass.known.get(&DeclRef::Rule(r)).cloned() else { return Vec::new() };
        let vals: Vec<Val> = vals.iter().map(|v| v.clone().unwrap_or_default()).collect();
        let (given, under): (Vec<Flow>, _) = (vals.iter().map(Val::all).collect(), self.total());
        let params = self.pass.p.rule(r).params.iter().enumerate().filter(|(_, x)| x.mode == Mode::Mut);
        let left = params.filter_map(|(i, _)| Some((i, known.left.get(i)?.clone())));
        left.map(|(i, flow)| (i, self.flow_of(flow, &vals, &given, &under))).collect()
    }

    /// `event.emit(..)`: each listener runs in a commit of its own, and nobody here learns how it ends.
    pub(super) fn emit(&mut self, event: EventId, args: &'p Args, at: Span) -> Val {
        let e = self.pass.p.event(event);
        let vals = self.sent(&e.params, args, &format!("the event `{}`", e.info.name));
        // Each runs by itself. Where two put the same away the first by its name is spoken of.
        let mut listeners: Vec<_> = e.listeners.iter().collect();
        listeners.sort_by_key(|l| self.pass.p.qualified(&self.pass.p.rule(l.rule).info));
        for l in listeners {
            let given = l.args.iter().map(|i| i.map(|i| vals.get(i as usize).cloned().unwrap_or_default())).collect();
            self.elsewhere(|w| _ = w.run_of(DeclRef::Rule(l.rule), given, at));
        }
        Val::default()
    }

    pub(super) fn start(&mut self, task: RuleId, args: &'p Args, at: Span) -> Val {
        let d = self.pass.p.rule(task);
        let vals = self.sent(&d.params, args, &format!("the task `{}`", d.info.name));
        let given = vals.into_iter().map(Some).collect();
        self.elsewhere(|w| _ = w.run_of(DeclRef::Rule(task), given, at));
        Val::default()
    }

    /// What is kept for somebody else to run with: a parameter says whose it is where it is a row, or holds rows.
    fn sent(&mut self, params: &'p [Param], args: &'p Args, to: &str) -> Vec<Val> {
        let mut out = Vec::new();
        for (i, x) in params.iter().enumerate() {
            let given = args.get(i).and_then(Option::as_ref);
            let v = match (given, &x.default) {
                (Some(a), _) => self.expr(a),
                // It sees the parameters before it, and nothing of who sends.
                (None, Some(d)) => {
                    let before = params.iter().map(|x| x.name.as_str()).zip(out.iter().cloned()).collect();
                    let env = std::mem::replace(&mut self.stand.env, before);
                    let v = self.expr(d);
                    self.stand.env = env;
                    v
                }
                (None, None) => Val::default(),
            };
            self.enters(&v, &x.ty, given.map_or(x.span, |a| a.span));
            let ty = erase(self.pass.p, &x.ty, &[]);
            let row = if let crate::ty::Type::Named(t, _) = &ty { self.tenant(&v, *t) } else { None };
            let sink = match row {
                Some((group, whose)) => Sink::Tenant(group, whose),
                None => Sink::Place(self.pass.groups_in(&ty)),
            };
            self.put(v.all(), &sink, given.map_or(x.span, |a| a.span), &format!("`{}` of {to}", x.name));
            out.push(v);
        }
        out
    }

    /// Writes that happen now, and are the declaration's.
    pub(super) fn write_down(&mut self, writes: &Writes) {
        self.known.writes.add(writes);
        self.written(writes);
    }
}

/// Whether what stands at `at` uses a name that the function around it binds, `x` of `x => owners(x)`: outside of that
/// function there is none.
fn is_bound_beside(p: &Program, at: Span) -> bool {
    let holds = |outer: Span, inner: Span| outer.file == inner.file && outer.lo <= inner.lo && inner.hi <= outer.hi;
    let around: Vec<Span> = p.lambdas.iter().map(|l| l.span).filter(|l| holds(*l, at)).collect();
    p.names_in(at).any(|n| match n.to {
        NameTarget::Local(bound) => around.iter().any(|l| holds(*l, bound)) && !holds(at, bound),
        _ => false,
    })
}
