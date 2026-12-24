//! One body: whose rows each value in it is made of, and what it hangs on that each statement runs.

use super::branch::{Log, Stand, Way, Writes};
use super::call::Known;
use super::flow::{Flow, Val, Whose};
use super::place::Sink;
use super::term::{Fact, Facts, Moment, Term};
use super::{Group, Pass};
use crate::ty::{Type, erase};
use spec_lang_diag::Edit;
use spec_lang_ir::{
    Block, Contract, DeclRef, Expr, ExprKind, Failure, Guard, Mode, MutOp, Param, RuleKind, Stmt, StmtKind,
};
use spec_lang_syntax::Span;

pub(super) struct Walk<'a, 'p> {
    pub(super) pass: &'a mut Pass<'p>,
    pub(super) decl: DeclRef,
    pub(super) is_task: bool,
    pub(super) stand: Stand<'p>,
    /// The next number of a moment or a name.
    pub(super) next: Moment,
    /// The conditions that decide whether what comes next runs, for as long as they do.
    pub(super) under: Flow,
    /// What can fail in each `x else y` around: whether it does decides what comes of that alone.
    pub(super) caught: Vec<Flow>,
    /// How many places where it can fail were seen.
    pub(super) halts: usize,
    /// What each block around has given by `return`.
    pub(super) gives: Vec<Option<Val>>,
    /// What is learned of the declaration.
    pub(super) known: Known,
    /// The edits that were offered, and whose rows were said to go too far: one cause is said once.
    pub(super) offered: Vec<Vec<Edit>>,
    pub(super) said: Vec<(Group, Whose)>,
}

impl<'a, 'p> Walk<'a, 'p> {
    /// What is known of a call of `d` after one more reading. The last one says what is wrong, too.
    pub(super) fn read(pass: &'a mut Pass<'p>, d: DeclRef) -> Known {
        let Some((params, is_task)) = Self::parts(pass, d) else { return Known::default() };
        let env = params.iter().enumerate().map(|(i, x)| (x.name.as_str(), Val::param(i))).collect();
        let stand = Stand {
            env,
            facts: Facts::default(),
            log: Log::default(),
            hang: Flow::default(),
            left: Flow::default(),
            is_gone: false,
        };
        let mut walk = Walk {
            pass,
            decl: d,
            is_task,
            stand,
            next: 1,
            under: Flow::under(),
            caught: Vec::new(),
            halts: 0,
            gives: Vec::new(),
            known: Known::default(),
            offered: Vec::new(),
            said: Vec::new(),
        };
        walk.defaults(params);
        walk.declaration();
        walk.known
    }

    /// `None` for what is no code of the program, and for what is asked of a trace: only laws and tests do that.
    fn parts(pass: &Pass<'p>, d: DeclRef) -> Option<(&'p [Param], bool)> {
        let p = pass.p;
        let (params, is_task) = match d {
            DeclRef::Fn(f) => (&p.func(f).params, false),
            DeclRef::Rule(r) => (&p.rule(r).params, p.rule(r).kind == RuleKind::Task),
            _ => return None,
        };
        let of_a_run = |t: &Type| {
            matches!(
                t,
                Type::Event(_) | Type::Reply(_) | Type::Step(_) | Type::Trace(_) | Type::World(_) | Type::Result(_)
            )
        };
        let is_asked = params.iter().any(|x| erase(p, &x.ty, &[]).any(&of_a_run));
        (!is_asked).then_some((params.as_slice(), is_task))
    }

    /// A parameter that is not given is what its default is, of those before it.
    fn defaults(&mut self, params: &'p [Param]) {
        for (i, x) in params.iter().enumerate() {
            let flow = x.default.as_ref().map_or_else(Flow::default, |d| self.expr(d).all());
            self.stand.env[i].1.flow.add(flow.clone());
            self.known.defaults.push(self.exported(flow));
        }
    }

    fn declaration(&mut self) {
        let p = self.pass.p;
        match self.decl {
            DeclRef::Fn(f) => {
                let d = p.func(f);
                self.guards(&d.access);
                self.contracts(&d.pre);
                self.body(d.body.expr());
            }
            DeclRef::Rule(r) => {
                let d = p.rule(r);
                self.guards(&d.access);
                if let Some(key) = &d.idempotent {
                    let flow = self.expr(key).all();
                    self.put(flow, &Sink::nobodys(), key.span, "the key of its runs");
                }
                self.contracts(&d.pre);
                self.guards(&d.guards);
                self.body(d.body.expr());
                for (i, x) in d.params.iter().enumerate() {
                    let left = if x.mode == Mode::Mut { self.stand.env[i].1.all() } else { Flow::default() };
                    let left = self.exported(left);
                    self.known.left.push(left);
                }
                for out in d.retry.iter().filter_map(|r| r.exhausted.as_ref()) {
                    let args = out.args.iter().map(|i| i.map(|i| Val::param(i as usize))).collect();
                    self.elsewhere(|w| _ = w.run_of(DeclRef::Rule(out.rule), args, out.span));
                }
            }
            _ => {}
        }
    }

    /// Its value is its reply; without one it is the caller's or somebody else's to say.
    fn body(&mut self, e: Option<&'p Expr>) {
        let Some(e) = e else {
            let all = self.stand.env.iter().fold(Flow::default(), |out, (_, v)| out.join(v.all()));
            self.known.value = Val::of(self.exported(all));
            return;
        };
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
        self.known.gives(&self.stand, self.told(v, e));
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

    /// Who is refused learns that the condition did not hold, or could not be asked: that is one answer.
    fn guards(&mut self, guards: &'p [Guard]) {
        for g in guards {
            let (hang, before) = (self.stand.hang.clone(), self.stand.facts.clone());
            self.caught.push(Flow::default());
            let v = self.expr(&g.cond);
            let failed = self.caught.pop().unwrap_or_default();
            let is_asked = failed.is_empty();
            let flow = self.stand.facts.narrowed(v.all().join(failed), &v.truths.yes);
            self.stand.hang = hang;
            let facts = std::mem::replace(&mut self.stand.facts, before);
            if is_asked {
                v.truths.no.iter().for_each(|f| self.stand.facts.learn(f));
            }
            let under = self.under.clone();
            self.under.add(flow.clone());
            let data = self.data(&g.error);
            self.under = under;
            self.stand.facts = facts;
            self.halt(data, g.span, "the refusal");
            self.halt(flow, g.cond.span, "whether the call is refused");
            v.truths.yes.iter().for_each(|f| self.stand.facts.learn(f));
        }
    }

    fn contracts(&mut self, all: &'p [Contract]) {
        for c in all {
            let v = self.expr(&c.cond);
            let flow = self.stand.facts.narrowed(v.all(), &v.truths.yes);
            self.halt(flow, c.cond.span, "whether the call is refused");
            v.truths.yes.iter().for_each(|f| self.stand.facts.learn(f));
        }
    }

    /// All that decides whether the body comes here.
    pub(super) fn total(&self) -> Flow {
        self.under.clone().join(self.stand.hang.clone()).join(self.stand.left.clone())
    }

    /// It may end here in a failure, or with this data in it, and `flow` decides.
    pub(super) fn halt(&mut self, flow: Flow, at: Span, what: &str) {
        let flow = self.settled(flow.join(self.total()));
        self.halts += 1;
        if let Some(caught) = self.caught.last_mut() {
            caught.add(flow.clone());
        } else {
            self.tell(&flow, at, what);
            let out = self.exported(flow.clone());
            self.known.ends.add(out);
        }
        // That it goes on tells whoever is answered what a refusal does, and that was looked at here.
        let is_told = self.pass.answers.get(&self.decl).is_some_and(|a| a.is_somebody());
        self.stand.hang.add(if is_told { flow.params_only() } else { flow });
    }

    /// The data of an error.
    pub(super) fn data(&mut self, f: &'p Failure) -> Flow {
        let flow = f.args.iter().flatten().fold(Flow::default(), |out, x| out.join(self.expr(x).all()));
        if self.is_task {
            let what = format!("the error `{}`, which `tasks.dead` keeps", f.error.name);
            self.put(flow.clone(), &Sink::nobodys(), f.error.span, &what);
        }
        flow
    }

    /// Runs `f`, which happens at another time than what comes next: what it knows and changes is not known here.
    pub(super) fn elsewhere(&mut self, f: impl FnOnce(&mut Self)) {
        let stand = self.stand.clone();
        self.written(&Writes { all: true, ..Writes::default() });
        self.caught.push(Flow::default());
        f(self);
        self.caught.pop();
        self.stand = stand;
    }

    // ---- statements ----

    /// The value of a block is its `return`.
    pub(super) fn value_of(&mut self, b: &'p Block) -> Val {
        let (left, is_whole) = (self.stand.left.clone(), self.gives.is_empty());
        self.gives.push(None);
        self.block(b);
        let mut out = self.gives.pop().flatten().unwrap_or_default();
        if !is_whole {
            (self.stand.left, self.stand.is_gone) = (left, false);
        } else if !self.stand.is_gone {
            // It gives nothing, and that is told too.
            out.flow.add(self.total());
        }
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
            StmtKind::Let { name, value, .. } => {
                let how = format!("it is `{name}`");
                let v = self.expr(value);
                let v = self.stepped(v, s.span, &how).with(self.total());
                self.bind(name, v);
            }
            StmtKind::Assign { place, value } => {
                let v = self.expr(value);
                self.write(place, v, value.span, true);
            }
            StmtKind::Mutate { place, op, args } => {
                let flow = args.iter().fold(Flow::default(), |out, x| out.join(self.expr(x).all()));
                let gone = if *op == MutOp::Remove { args.first() } else { None };
                self.mutate(place, gone, flow, s.span);
            }
            StmtKind::MemberCall { place, args, .. } => {
                let flow = args.iter().fold(Flow::default(), |out, x| out.join(self.expr(&x.value).all()));
                self.mutate(place, None, flow, s.span);
            }
            StmtKind::Expr(e) => _ = self.expr(e),
            StmtKind::Assert(e) => {
                let flow = self.expr(e).all();
                self.halt(flow, e.span, "whether it holds");
            }
            StmtKind::Return(e) => {
                let v = e.as_ref().map_or_else(Val::default, |e| self.expr(e));
                let mut v = v.with(self.total());
                v.flow = self.settled(v.flow);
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
            StmtKind::Expect { subject, .. } => _ = self.expr(subject),
        }
    }

    /// Runs `f` where `flow` decides whether it runs, and `known` holds. What it leaves is called by what is known there.
    pub(super) fn when<T>(&mut self, flow: Flow, known: &[Fact], f: impl FnOnce(&mut Self) -> T) -> T {
        known.iter().for_each(|k| self.stand.facts.learn(k));
        let out = self.beneath(flow, f);
        let facts = self.stand.facts.clone();
        for i in 0..self.stand.env.len() {
            let v = std::mem::take(&mut self.stand.env[i].1);
            self.stand.env[i].1 = Val { flow: self.leaving(&facts, v.flow.clone()), ..v };
        }
        self.stand.hang = self.leaving(&facts, self.stand.hang.clone());
        self.stand.left = self.leaving(&facts, self.stand.left.clone());
        out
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
