//! One body: whose rows each value in it is made of, and what it hangs on that each statement runs.

use super::branch::{Stand, Way, Writes};
use super::call::Known;
use super::flow::{Flow, Val, Whose};
use super::place::Sink;
use super::term::{Fact, Moment, Term};
use super::{Group, Pass};
use crate::ty::Type;
use spec_lang_diag::Edit;
use spec_lang_ir::entries::Ask;
use spec_lang_ir::{Block, DeclRef, Expr, ExprId, ExprKind, Failure, MutOp, Stmt, StmtKind, Ty, TypeDef};
use spec_lang_syntax::Span;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

/// A part of a body whose failure is somebody's to handle: `x` in `x else y`, the condition of a `@guard`, a listener.
#[derive(Default)]
pub(super) struct Caught {
    /// It runs in a commit of its own, and nobody here learns how that ends.
    is_apart: bool,
    /// Whether it fails: that decides what comes of it alone.
    fails: Flow,
    /// Whether the run stops in it, which nothing handles.
    stops: Flow,
}

pub(super) struct Walk<'a, 'p> {
    pub(super) pass: &'a mut Pass<'p>,
    pub(super) decl: DeclRef,
    pub(super) is_task: bool,
    pub(super) stand: Stand<'p>,
    /// The next number of a moment or a name.
    pub(super) next: Moment,
    /// The conditions that decide whether what comes next runs, for as long as they do.
    pub(super) under: Flow,
    /// What ends each part around whose end is not the end of the call.
    pub(super) caught: Vec<Caught>,
    /// How many places where it can fail were seen.
    pub(super) halts: usize,
    /// What each block around has given by `return`.
    pub(super) gives: Vec<Option<Val>>,
    /// Where each `return` of each block around stands.
    pub(super) ends: Vec<Vec<Stand<'p>>>,
    /// What each `old(..)` of its `@post` was before the body.
    pub(super) olds: BTreeMap<ExprId, Val>,
    /// The declared type of what a name is, where it was held to one.
    pub(super) kinds: BTreeMap<Moment, Cow<'p, Ty>>,
    /// The names of the `Map`s: a key that is not there is no mistake in a write.
    pub(super) maps: BTreeSet<&'p str>,
    /// The names of ids that were made here: no state has a row under one but for what was written since.
    pub(super) unused: BTreeSet<Moment>,
    /// Whether it comes to `@access` later: that is no way to keep a caller from what is read before.
    pub(super) is_unasked: bool,
    /// The writes that stop the run unless its `@uses` names the entry.
    pub(super) asks: &'p [Ask],
    /// What is learned of the declaration.
    pub(super) known: Known,
    /// The edits that were offered, and whose rows were said to go too far: one cause is said once.
    pub(super) offered: Vec<Vec<Edit>>,
    pub(super) said: Vec<(Group, Whose)>,
}

impl<'p> Walk<'_, 'p> {
    /// Its value is its reply.
    pub(super) fn body(&mut self, e: &'p Expr) -> Val {
        let v = match &e.kind {
            ExprKind::Block(b) => self.value_of(b),
            _ => {
                // A block inside is a value of its own.
                self.gives.push(None);
                let v = self.expr(e);
                self.gives.pop();
                self.reply(v, e.span)
            }
        };
        self.told(v, e)
    }

    /// `v`, the value of `e`, with every field that can be said of it.
    fn told(&self, mut v: Val, e: &Expr) -> Val {
        if let Some(Type::Named(t, _)) = self.pass.typed.ty(e) {
            for i in (0..).take(self.fields_of(*t).len()) {
                v.fields.extend(self.field(&v, *t, i).map(|term| (i, term)));
            }
        }
        v
    }

    /// `v` is what the declaration gives to whoever called it.
    fn reply(&mut self, v: Val, at: Span) -> Val {
        let v = v.with(self.total());
        let flow = v.all();
        self.tell(&flow, at, "the reply");
        v
    }

    /// All that decides whether the body comes here.
    pub(super) fn total(&self) -> Flow {
        self.under.clone().join(self.stand.hang.clone()).join(self.stand.left.clone())
    }

    /// It may end here in a failure, or with this data in it, and `flow` decides: `else` handles that.
    pub(super) fn halt(&mut self, flow: Flow, at: Span, what: &str) {
        let flow = self.settled(flow.join(self.total()));
        self.halts += 1;
        if let Some(caught) = self.caught.last_mut() {
            caught.fails.add(flow.clone());
        } else {
            self.tell(&flow, at, what);
            let out = self.exported(flow.clone());
            self.known.ends.add(out);
        }
        self.stand.hang.add(self.going_on(flow));
    }

    /// The run may stop here, and `flow` decides: a contract or a claim is broken, which is a mistake that nothing handles.
    pub(super) fn stop(&mut self, flow: Flow, at: Span, what: &str) {
        let flow = self.settled(flow.join(self.total()));
        self.halts += 1;
        if self.caught.iter().all(|c| !c.is_apart) {
            self.tell(&flow, at, what);
            let out = self.exported(flow.clone());
            self.known.stops.add(out);
        }
        let on = self.going_on(flow);
        for caught in self.caught.iter_mut().rev().take_while(|c| !c.is_apart) {
            caught.stops.add(on.clone());
        }
        self.stand.hang.add(on);
    }

    /// What hangs on `flow` behind a place where it decides whether the body goes on. That it does tells whoever is answered
    /// what a refusal does, and that was looked at there.
    fn going_on(&self, flow: Flow) -> Flow {
        let is_told = self.pass.answers.get(&self.decl).is_some_and(|a| a.is_somebody());
        if is_told { flow.params_only() } else { flow }
    }

    /// The data of an error.
    pub(super) fn data(&mut self, f: &'p Failure) -> Flow {
        let flow = match f.error.ty.map(|t| &self.pass.p.ty(t).def) {
            Some(TypeDef::Record(fields)) if !f.args.is_empty() => {
                self.built(fields, &[], &f.args).iter().fold(Flow::default(), |out, v| out.join(v.all()))
            }
            _ => self.all(f.args.iter().flatten()),
        };
        if self.is_task {
            let what = format!("the error `{}`, which `tasks.dead` keeps", f.error.name);
            self.put(flow.clone(), &Sink::nobodys(), f.error.span, &what);
        }
        flow
    }

    /// Runs `f`, whose failures are handled right behind it: what decides whether there is one, and nothing that comes next
    /// hangs on that.
    pub(super) fn handled<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> (T, Flow) {
        let hang = self.stand.hang.clone();
        self.caught.push(Caught::default());
        let out = f(self);
        let caught = self.caught.pop().unwrap_or_default();
        self.stand.hang = hang.join(caught.stops);
        (out, caught.fails)
    }

    /// Runs `f`, which happens at another time than what comes next: what it knows and changes is not known here.
    pub(super) fn elsewhere(&mut self, f: impl FnOnce(&mut Self)) {
        let stand = self.stand.clone();
        self.written(&Writes { all: true, ..Writes::default() });
        self.caught.push(Caught { is_apart: true, ..Caught::default() });
        f(self);
        self.caught.pop();
        self.stand = stand;
    }

    // ---- statements ----

    /// The value of a block is its `return`: it goes on behind the block from wherever one stands.
    pub(super) fn value_of(&mut self, b: &'p Block) -> Val {
        let (start, since, is_whole) = (self.stand.clone(), self.next, self.gives.is_empty());
        self.gives.push(None);
        self.ends.push(Vec::new());
        self.block(b);
        let mut out = self.gives.pop().flatten().unwrap_or_default();
        if is_whole && !self.stand.is_gone {
            // It gives nothing, and that is told too.
            out.flow.add(self.total());
        }
        let mut ends = self.ends.pop().unwrap_or_default();
        ends.push(self.stand.clone());
        let left = start.left.clone();
        self.meet(start, since, ends);
        self.stand.left = left;
        out
    }

    pub(super) fn block(&mut self, b: &'p Block) {
        let mark = self.stand.env.len();
        for s in &b.stmts {
            if !self.stand.is_gone {
                self.stmt(s);
            }
        }
        self.stand.env.truncate(mark);
    }

    pub(super) fn bind(&mut self, name: &'p str, mut v: Val) {
        if v.term.is_none() {
            v.term = Some(Term::Local(self.fresh()));
        }
        self.stand.env.push((name, v));
    }

    fn stmt(&mut self, s: &'p Stmt) {
        match &s.kind {
            StmtKind::Let { name, mutable: _, ty, value } => {
                let how = format!("it is `{name}`");
                let v = self.expr(value);
                if let Some(ty) = ty {
                    self.enters(&v, ty, value.span);
                }
                self.is_a_map(name, self.pass.typed.ty(value));
                let v = self.stepped(v, s.span, &how).with(self.total());
                let is_new = v.term.is_none();
                self.bind(name, v);
                if let (Some(ty), Some(Term::Local(n)), true) = (ty, &self.local(name).term, is_new) {
                    self.kinds.insert(*n, Cow::Borrowed(ty));
                }
            }
            StmtKind::Assign { place, value } => {
                let v = self.expr(value);
                self.write(place, v, value.span, true);
            }
            StmtKind::Mutate { place, op, args } => {
                let args: Vec<Val> = args.iter().map(|x| self.expr(x)).collect();
                self.mutate(place, *op, &args, s.span);
            }
            StmtKind::MemberCall { place, args, .. } => {
                // Called by its name before it is known what it is: it may be any.
                let args: Vec<Val> = args.iter().map(|x| self.expr(&x.value)).collect();
                self.mutate(place, MutOp::Insert, &args, s.span);
            }
            StmtKind::Expr(e) => _ = self.expr(e),
            StmtKind::Assert(e) => {
                let flow = self.expr(e).all();
                self.stop(flow, e.span, "whether it holds");
            }
            StmtKind::Return(e) => {
                let v = e.as_ref().map_or_else(Val::default, |e| self.expr(e));
                let mut v = self.named(v.with(self.total()));
                if self.gives.len() == 1 {
                    let at = e.as_ref().map_or(s.span, |e| e.span);
                    v = self.reply(v, at);
                }
                let left = self.settled(self.total());
                self.stand.left.add(left);
                if let Some(gives) = self.gives.last_mut() {
                    *gives = Some(match gives.take() {
                        Some(before) => before.or(v),
                        None => v,
                    });
                }
                self.leave();
                if let Some(ends) = self.ends.last_mut() {
                    ends.push(self.stand.clone());
                }
                self.stand.is_gone = true;
            }
            StmtKind::For { var, iter, body } => {
                let all = self.expr(iter);
                self.again(&mut |w| {
                    let (item, here) = w.item(&all);
                    w.beneath(here, |w| {
                        w.stand.env.push((var, item));
                        w.block(body);
                        w.stand.env.pop();
                    });
                });
            }
            StmtKind::While { cond, body } => self.again(&mut |w| {
                let c = w.expr(cond);
                w.beneath(c.all(), |w| {
                    c.truths.yes.iter().for_each(|f| w.stand.facts.learn(f));
                    w.block(body);
                });
            }),
            StmtKind::If { cond, then, els } => {
                let c = &self.expr(cond);
                let ways = [(Some(then), &c.truths.yes), (els.as_ref(), &c.truths.no)];
                let ways = ways.map(|(b, known)| -> Way<'_, Self> {
                    Box::new(move |w| {
                        w.when(c.all(), known, |w| b.into_iter().for_each(|b| w.block(b)));
                        None
                    })
                });
                self.one_of(ways);
            }
            StmtKind::Match { scrutinee, arms } => {
                let v = &self.expr(scrutinee);
                let ways = arms.iter().map(|a| -> Way<'_, Self> {
                    Box::new(move |w| {
                        let asked = w.pattern(&a.pattern, v);
                        w.when(v.all().join(asked), &[], |w| w.block(&a.body));
                        None
                    })
                });
                self.one_of(ways);
            }
            // Of a test.
            StmtKind::Expect { subject, expect: _ } => _ = self.expr(subject),
        }
    }

    /// Runs `f` where `flow` decides whether it runs, and `known` holds. What it leaves is called by what is known there.
    pub(super) fn when<T>(&mut self, flow: Flow, known: &[Fact], f: impl FnOnce(&mut Self) -> T) -> T {
        known.iter().for_each(|k| self.stand.facts.learn(k));
        let out = self.beneath(flow, f);
        self.leave();
        out
    }

    /// It goes on where what is known here is not: all it has is called by that before.
    fn leave(&mut self) {
        let facts = self.stand.facts.clone();
        for i in 0..self.stand.env.len() {
            let v = std::mem::take(&mut self.stand.env[i].1);
            self.stand.env[i].1 = Val { flow: self.leaving(&facts, v.flow.clone()), ..v };
        }
        self.stand.hang = self.leaving(&facts, self.stand.hang.clone());
        self.stand.left = self.leaving(&facts, self.stand.left.clone());
    }

    pub(super) fn beneath<T>(&mut self, flow: Flow, f: impl FnOnce(&mut Self) -> T) -> T {
        let under = self.under.clone();
        let flow = self.settled(flow);
        self.under.add(flow);
        let out = f(self);
        self.under = under;
        out
    }
}
