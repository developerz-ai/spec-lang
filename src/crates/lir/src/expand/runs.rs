//! The runs of a task, by key, and the rules that take one from its start to its end (`README.md`, Tasks).

use super::index::{Awake, Indices};
use super::kernel::{Clock, Queue, upper};
use super::make::{At, Cases, Making, Named, Shape, flat, id32, is_whole_call, named, place, step};
use super::steps::{asks_and_races, awaits, is_of_a_run, waits_until};
use crate::node::*;
use crate::program::*;
use crate::rewrite::{Rewrite, inside};
use crate::{LTy, Lir, Prim, walk};
use spec_lang_ir::{Backoff, FnId, RuleId, StateId, TypeId};
use std::collections::{BTreeMap, BTreeSet};

/// The variants of what a run came to.
pub(super) const LIVE: usize = 0;
const WELL: usize = 1;
const FAILED: usize = 2;

/// The variants of what a start did.
const BEGAN: usize = 0;
const JOINED: usize = 1;
const KNOWN: usize = 2;

const SECOND: i128 = 1_000_000_000;

/// One task's table, and what is made for it.
#[derive(Debug)]
pub(super) struct Runs {
    pub(super) task: RuleId,
    pub(super) name: String,
    pub(super) key: LTy,
    /// Whether the key is the program's (`@idempotent`): then the table keeps how the run ended.
    pub(super) keyed: bool,
    /// Whether an attempt can wait for a backoff.
    pub(super) sleeps: bool,
    args: Vec<Named>,
    /// The record of these that a run keeps.
    given: Shape,
    pub(super) result: LTy,
    pub(super) run: Shape,
    /// The sites at which it can come to wait for a run.
    pub(super) awaits: BTreeSet<u32>,
    end: Cases,
    started: Cases,
    pub(super) table: StateId,
    pub(super) index: Indices,
    /// The variant of a turn that a run of it is.
    pub(super) tag: usize,
    pub(super) start: RuleId,
    began: RuleId,
    noted: FnId,
    note: RuleId,
    wake: RuleId,
    well: RuleId,
    failed: RuleId,
    facts: Option<FnId>,
    pub(super) called: Option<Called>,
    pub(super) hold: Option<RuleId>,
    asks: Option<Asks>,
}

/// What can wait for a run: one variant for each task that another calls and that has a run of its own, with its key.
pub(super) struct Waited {
    pub(super) sum: Cases,
    /// The task of each variant.
    pub(super) of: Vec<RuleId>,
}

impl Waited {
    /// `awaits`: the sites of calls, each with the task that it calls.
    pub(super) fn make(m: &mut Making<'_>, at: At, awaits: &BTreeMap<u32, RuleId>) -> Option<Waited> {
        let of: Vec<RuleId> = awaits.values().copied().collect::<BTreeSet<_>>().into_iter().collect();
        let one = |t: &RuleId| {
            let d = m.lir.rule(*t);
            (format!("On{}", upper(&flat(&d.info))), vec![named("key", key_type(d))])
        };
        let variants: Vec<_> = of.iter().map(one).collect();
        (!of.is_empty()).then(|| Waited { sum: m.sum(at, "Waited", variants), of })
    }

    pub(super) fn ty(&self) -> LTy {
        self.sum.ty()
    }

    pub(super) fn list(&self) -> LTy {
        LTy::list(self.ty())
    }

    /// The run of `task` under this key.
    pub(super) fn on(&self, at: At, task: RuleId, key: Expr) -> Option<Expr> {
        Some(at.variant(&self.sum, self.of.iter().position(|t| *t == task)?, vec![key]))
    }
}

/// What the runs of a task are known by.
pub(super) fn key_type(task: &Rule) -> LTy {
    task.replay.as_ref().map_or(LTy::Int, |r| r.key.ty.clone())
}

/// `tasks.dead`: the state and its record.
pub(super) struct Dead {
    state: StateId,
    shape: Shape,
}

impl Dead {
    pub(super) fn make(m: &mut Making<'_>, at: At) -> Dead {
        let fields = ["task", "key", "attempt", "error", "at"].into_iter().zip([
            LTy::Text,
            LTy::Text,
            LTy::Int,
            LTy::Text,
            LTy::Time,
        ]);
        let fields = fields.map(|(n, t)| named(n, t)).collect();
        // A program that names the type means core's.
        let own = m.lir.types.iter().position(|t| t.info.qualified == "core.Dead");
        let shape = match own {
            Some(i) => Shape::of(TypeId(id32(i)), fields),
            None => m.record(at, "Dead", fields),
        };
        let state = m.state(at, "dead", LTy::list(shape.ty()), None);
        Dead { state, shape }
    }

    pub(super) fn read(&self, at: At) -> Expr {
        at.state(self.state, &LTy::list(self.shape.ty()))
    }

    /// Without the run of this key, and then `last` if there is one.
    fn replace(&self, at: At, task: &str, key: Expr, last: Option<Expr>) -> Stmt {
        let d = named("dead", self.shape.ty());
        let ty = LTy::list(self.shape.ty());
        let same_task =
            at.eq(at.field(&self.shape, at.local(&d), "task"), at.e(ExprKind::Text(task.into()), LTy::Text));
        let captures = match &key.kind {
            ExprKind::Local(n) => vec![(n.clone(), key.ty.clone())],
            _ => Vec::new(),
        };
        let same_key = at.eq(at.field(&self.shape, at.local(&d), "key"), key);
        let other = Lambda {
            params: vec![d.clone()],
            captures,
            result: LTy::Bool,
            body: LambdaBody::Expr(at.not(at.logic(Logic::And, same_task, same_key))),
        };
        let other = at.e(ExprKind::Lambda(Box::new(other)), LTy::func(vec![d.1], LTy::Bool));
        let mut all = at.prim(Prim::ListFilter, vec![self.read(at), other], ty.clone());
        if let Some(last) = last {
            let last = at.e(ExprKind::List(vec![last]), ty.clone());
            all = at.prim(Prim::ListConcat, vec![all, last], ty.clone());
        }
        at.assign(place(PlaceRoot::State(self.state), Vec::new(), ty), all)
    }
}

/// What every run of a program shares.
pub(super) struct Shared<'a> {
    pub(super) queue: &'a Queue,
    pub(super) awake: Option<&'a Awake>,
    pub(super) dead: &'a Dead,
    /// The sum of what a step can give, one variant for each site.
    pub(super) entry: Cases,
    /// The variant of it for a call that waits for a run.
    pub(super) waits: usize,
    pub(super) waited: Option<Waited>,
    /// What a body may ask of its run, where one does.
    pub(super) facts: Option<Shape>,
}

/// `Facts`, when some body asks something of its run.
pub(super) fn facts(m: &mut Making<'_>, at: At) -> Option<Shape> {
    let mut asks = false;
    let bodies = m.lir.rules.iter().filter_map(|r| r.body.expr());
    bodies.for_each(|body| walk::exprs(body, &mut |e| asks |= is_of_a_run(e)));
    let fields = [("attempt", LTy::Int), ("due", LTy::Time), ("key", LTy::Text)].map(|(n, t)| named(n, t));
    asks.then(|| m.record(at, "Facts", fields.to_vec()))
}

pub(super) fn make(m: &mut Making<'_>, (task, tag): (RuleId, usize), shared: &Shared<'_>) -> Runs {
    let at = m.at(m.lir.rule(task).info.span, "task");
    let d = m.lir.rule(task);
    let name = flat(&d.info);
    let args: Vec<Named> = d.params.iter().map(|p| (p.name.clone(), p.ty.clone())).collect();
    let result = d.result.clone();
    let mut key_of = d.replay.as_ref().map(|r| r.key.clone());
    // The key of a run that is about to start: it is due now.
    key_of.iter_mut().for_each(|key| Due { clock: shared.queue.clock }.expr(key));
    let retry = d.task.as_ref().map(|t| t.retry.clone()).unwrap_or_default();
    let key = key_type(m.lir.rule(task));
    let body = m.lir.rule(task).body.expr();
    let awaits = body.map(|e| awaits(m.lir, e)).unwrap_or_default();
    let until = body.is_some_and(|e| waits_until(m.lir, e));

    let end = m.sum(
        at,
        &format!("{}End", upper(&name)),
        vec![
            ("Live".into(), Vec::new()),
            ("Well".into(), vec![named("reply", result.clone())]),
            ("Failed".into(), Vec::new()),
        ],
    );
    let journal = LTy::map(LTy::list(LTy::Int), shared.entry.ty());
    // By their names: a store outlives the program, and the next one may have them in another order.
    let given = m.record(at, &format!("{}Args", upper(&name)), args.clone());
    let mut fields = vec![
        named("number", LTy::Int),
        named("key", key.clone()),
        named("args", given.ty()),
        named("attempt", LTy::Int),
        named("tries", LTy::Int),
        named("began", LTy::option(LTy::Time)),
        named("sleeps", LTy::option(LTy::Time)),
        named("journal", journal),
        named("end", end.ty()),
    ];
    fields.extend(shared.facts.as_ref().map(|_| named("due", LTy::Time)));
    fields.extend(shared.waited.as_ref().filter(|_| !awaits.is_empty()).map(|w| named("waits", w.list())));
    let run = m.record(at, &format!("{}Run", upper(&name)), fields);
    let started = m.sum(
        at,
        &format!("{}Started", upper(&name)),
        vec![
            ("Began".into(), vec![named("key", key.clone())]),
            ("Joined".into(), vec![named("key", key.clone())]),
            ("Known".into(), vec![named("reply", result.clone())]),
        ],
    );
    let (asks, races) = if m.has_app { asks_and_races(m.lir, m.lir.rule(task)) } else { (false, false) };
    let races = asks && races;
    let table = m.state(at, &format!("{name}_runs"), LTy::map(key.clone(), run.ty()), None);
    let mut runs = Runs {
        task,
        keyed: key_of.is_some(),
        sleeps: until || races || retry.iter().any(|r| !waits_not(r.backoff)),
        name,
        key,
        args,
        given,
        result,
        run,
        awaits,
        end,
        started,
        table,
        index: Indices::default(),
        tag,
        start: RuleId(0),
        began: RuleId(0),
        noted: FnId(0),
        note: RuleId(0),
        wake: RuleId(0),
        well: RuleId(0),
        failed: RuleId(0),
        facts: None,
        called: None,
        hold: None,
        asks: None,
    };
    runs.make_index(m, at, shared);
    if asks {
        let key = runs.key_param();
        let text = runs.key_text(at, &key);
        let said = m.func(at, &format!("{}_said", runs.name), &[key], text);
        let until = named("until", LTy::option(LTy::Time));
        let sleep = races.then(|| {
            let key = runs.key_param();
            let mut stmts = runs.write(at, &key, vec![("sleeps", at.local(&until))]);
            stmts.extend(runs.moves(at, &key));
            let body = at.value(stmts, LTy::Unit);
            m.rule(at, &format!("{}_sleep", runs.name), &[key, until], body)
        });
        runs.asks = Some(Asks { said, sleep });
    }
    runs.start = runs.start_rule(m, at, shared, key_of);
    runs.began = runs.began_rule(m, at, shared);
    runs.wake = runs.wake_rule(m, at, shared);
    runs.noted = runs.noted_fn(m, at, shared);
    runs.note = runs.note_rule(m, at, shared);
    runs.well = runs.well_rule(m, at, shared);
    runs.failed = runs.failed_rule(m, at, shared, &retry);
    runs.facts = shared.facts.as_ref().map(|facts| runs.facts_fn(m, at, facts));
    runs
}

fn waits_not(b: Backoff) -> bool {
    matches!(b, Backoff::None | Backoff::Fixed(0))
}

/// What a runtime needs of them.
pub(super) fn table(r: Runs) -> TaskRuns {
    TaskRuns {
        task: r.task,
        runs: r.table,
        live: r.index.live,
        indexed: r.index.indexed,
        dropped: r.index.dropped,
        start: r.start,
        began: r.began,
        noted: r.noted,
        note: r.note,
        wake: r.wake,
        well: r.well,
        failed: r.failed,
        facts: r.facts,
        called: r.called,
        hold: r.hold,
        asks: r.asks,
    }
}

/// `run.due` where there is no run yet.
struct Due {
    clock: Clock,
}

impl Rewrite for Due {
    fn expr(&mut self, e: &mut Expr) {
        inside(e, self);
        if is_of_a_run(e) {
            *e = self.clock.now(At { span: e.span, via: e.via });
        }
    }
}

impl Runs {
    pub(super) fn all(&self, at: At) -> Expr {
        at.state(self.table, &LTy::map(self.key.clone(), self.run.ty()))
    }

    pub(super) fn one(&self, at: At, key: &Named) -> Expr {
        at.prim(Prim::MapIndex, vec![self.all(at), at.local(key)], self.run.ty())
    }

    fn at_key(&self, at: At, key: &Named, rest: Vec<PlaceStep>, ty: LTy) -> Place {
        let path = std::iter::once(PlaceStep::MapKey(at.local(key))).chain(rest).collect();
        place(PlaceRoot::State(self.table), path, ty)
    }

    pub(super) fn key_param(&self) -> Named {
        named("key", self.key.clone())
    }

    /// `for run in runs.values { body }`.
    pub(super) fn each(&self, at: At, body: impl FnOnce(&Named, &Runs) -> Vec<Stmt>) -> Stmt {
        let run = named("run", self.run.ty());
        let all = at.prim(Prim::MapValues, vec![self.all(at)], LTy::list(self.run.ty()));
        at.for_(&run, all, body(&run, self))
    }

    /// It has not ended and waits for no backoff, nor for another run.
    pub(super) fn awake(&self, lir: &Lir, at: At, run: &Named) -> Expr {
        let sleeps = at.field(&self.run, at.local(run), "sleeps");
        let awake = at.if_some(lir.option_type, sleeps, "until", at.bool(false), at.bool(true));
        let lives = at.logic(Logic::And, self.is(at, at.field(&self.run, at.local(run), "end"), LIVE), awake);
        if self.awaits.is_empty() {
            return lives;
        }
        let waits = at.field(&self.run, at.local(run), "waits");
        at.logic(Logic::And, lives, at.eq(at.prim(Prim::ListSize, vec![waits], LTy::Int), at.int(0)))
    }

    /// What a run that goes on has in its fields.
    pub(super) fn awakes(&self, at: At, waited: Option<&Waited>) -> Vec<(&'static str, Expr)> {
        let waits = waited.filter(|_| !self.awaits.is_empty()).map(|w| ("waits", at.nothing(w.list())));
        std::iter::once(("sleeps", at.none(LTy::Time))).chain(waits).collect()
    }

    pub(super) fn is(&self, at: At, end: Expr, tag: usize) -> Expr {
        let of = |x| at.bool(x == tag);
        at.choose(end, (LIVE..=FAILED).map(|x| at.arm(&self.end, x, |_| of(x))).collect())
    }

    /// `rule (key)`: the attempt begins now.
    fn began_rule(&self, m: &mut Making<'_>, at: At, shared: &Shared<'_>) -> RuleId {
        let key = self.key_param();
        let began = self.write(at, &key, vec![("began", at.some(shared.queue.clock.now(at)))]);
        m.rule(at, &format!("{}_began", self.name), &[key], at.value(began, LTy::Unit))
    }

    /// `rule (key)`: it sleeps no more, and waits for nobody.
    fn wake_rule(&self, m: &mut Making<'_>, at: At, shared: &Shared<'_>) -> RuleId {
        let key = self.key_param();
        let mut stmts = self.write(at, &key, self.awakes(at, shared.waited.as_ref()));
        stmts.extend(self.moves(at, &key));
        m.rule(at, &format!("{}_wake", self.name), &[key], at.value(stmts, LTy::Unit))
    }

    pub(super) fn write(&self, at: At, key: &Named, fields: Vec<(&str, Expr)>) -> Vec<Stmt> {
        let one = |(field, value): (&str, Expr)| {
            at.assign(self.at_key(at, key, vec![step(&self.run, field)], value.ty.clone()), value)
        };
        fields.into_iter().map(one).collect()
    }

    /// `rule (the task's parameters) -> Started`: what a start is (`README.md`, Tasks, 1).
    fn start_rule(&self, m: &mut Making<'_>, at: At, shared: &Shared<'_>, key_of: Option<Expr>) -> RuleId {
        let q = shared.queue;
        let keyed = key_of.is_some();
        let is_whole = key_of.as_ref().is_some_and(|key| is_whole_call(key, &self.args));
        let [key, known, old] = ["run_key", "known", "old"].map(|n| m.unused(n));
        let (key, bind) = at.let_(&key, key_of.unwrap_or_else(|| q.count(at, "starts")));
        let args = at.record(&self.given, at.locals(&self.args));
        let mut stmts = vec![bind];
        let mut attempt = at.int(1);
        if keyed {
            let (known, bind) =
                at.let_(&known, at.prim(Prim::MapGet, vec![self.all(at), at.local(&key)], LTy::option(self.run.ty())));
            stmts.push(bind);
            let run = named(&old, self.run.ty());
            let known = |then: Expr, els: Expr| at.if_some(m.lir.option_type, at.local(&known), &old, then, els);
            let field = |f| at.field(&self.run, at.local(&run), f);
            if !is_whole {
                let same = known(at.eq(field("args"), args.clone()), at.bool(true));
                stmts.push(at.when(at.not(same), vec![at.s(StmtKind::Expr(at.fail("KeyReused")))]));
            }
            let live = known(self.is(at, field("end"), LIVE), at.bool(false));
            let joined = || at.variant(&self.started, JOINED, vec![at.local(&key)]);
            stmts.push(at.when(live, vec![at.ret(joined())]));
            let well = known(self.is(at, field("end"), WELL), at.bool(false));
            let reply = |x: usize| {
                at.arm(&self.end, x, |mut of| {
                    if x == WELL { at.variant(&self.started, KNOWN, vec![of.swap_remove(0)]) } else { joined() }
                })
            };
            let answer = at.choose(field("end"), (LIVE..=FAILED).map(reply).collect());
            stmts.push(at.when(well, vec![at.ret(known(answer, joined()))]));
            attempt = known(at.add(field("attempt"), 1), attempt);
        }
        let mut run = vec![
            q.count(at, "starts"),
            at.local(&key),
            args,
            attempt,
            at.int(1),
            at.none(LTy::Time),
            at.none(LTy::Time),
            self.empty_journal(at, shared),
            at.variant(&self.end, LIVE, Vec::new()),
        ];
        run.extend(shared.facts.as_ref().map(|_| q.clock.now(at)));
        run.extend(shared.waited.as_ref().filter(|_| !self.awaits.is_empty()).map(|w| at.nothing(w.list())));
        let run = at.record(&self.run, run);
        stmts.push(at.assign(self.at_key(at, &key, Vec::new(), self.run.ty()), run));
        stmts.extend(self.moves(at, &key));
        stmts.push(at.assign(q.count_place("starts"), at.add(q.count(at, "starts"), 1)));
        stmts.push(at.ret(at.variant(&self.started, BEGAN, vec![at.local(&key)])));
        let body = at.value(stmts, self.started.ty());
        let r = m.rule(at, &format!("{}_start", self.name), &self.args, body);
        let params =
            m.lir.rule(self.task).params.iter().map(|p| (p.check.clone(), p.default.clone())).collect::<Vec<_>>();
        for (p, (check, default)) in m.lir.rules[r.index()].params.iter_mut().zip(params) {
            (p.check, p.default, p.trusted) = (check, default, false);
        }
        // Who may not start it takes no key and learns of none. Each attempt asks again, as one look.
        let mut access = m.lir.rule(self.task).guards.clone();
        access.retain(|g| g.kind == GuardKind::Access);
        for g in &mut access {
            if let ExprKind::Look { value, .. } = &g.cond.kind {
                g.cond = (**value).clone();
            }
        }
        m.lir.rules[r.index()].guards = access;
        r
    }

    fn empty_journal(&self, at: At, shared: &Shared<'_>) -> Expr {
        at.e(ExprKind::MapOf(Vec::new()), LTy::map(LTy::list(LTy::Int), shared.entry.ty()))
    }

    /// `fn (key, path) -> Option[Entry]`.
    fn noted_fn(&self, m: &mut Making<'_>, at: At, shared: &Shared<'_>) -> FnId {
        let params = [self.key_param(), named("path", LTy::list(LTy::Int))];
        let journal = at.field(&self.run, self.one(at, &params[0]), "journal");
        let body = at.prim(Prim::MapGet, vec![journal, at.local(&params[1])], LTy::option(shared.entry.ty()));
        m.func(at, &format!("{}_noted", self.name), &params, body)
    }

    /// What the journal of the run has at `path`, to be written.
    pub(super) fn in_journal(&self, at: At, key: &Named, path: &Named, shared: &Shared<'_>) -> Place {
        let path = vec![step(&self.run, "journal"), PlaceStep::MapKey(at.local(path))];
        self.at_key(at, key, path, shared.entry.ty())
    }

    /// `rule (key, path, entry)`.
    fn note_rule(&self, m: &mut Making<'_>, at: At, shared: &Shared<'_>) -> RuleId {
        let entry = named("entry", shared.entry.ty());
        let params = [self.key_param(), named("path", LTy::list(LTy::Int)), entry];
        let to = self.in_journal(at, &params[0], &params[1], shared);
        let mut stmts = vec![at.assign(to, at.local(&params[2]))];
        stmts.extend(self.waits_noted(at, shared, &params[0], at.local(&params[2])));
        m.rule(at, &format!("{}_note", self.name), &params, at.value(stmts, LTy::Unit))
    }

    /// `fn (key) -> Facts`.
    fn facts_fn(&self, m: &mut Making<'_>, at: At, facts: &Shape) -> FnId {
        let key = self.key_param();
        let of = |name| at.field(&self.run, self.one(at, &key), name);
        let body = at.record(facts, vec![of("attempt"), of("due"), self.key_text(at, &key)]);
        m.func(at, &format!("{}_facts", self.name), std::slice::from_ref(&key), body)
    }

    /// The key as text: `tasks.dead` says it so.
    fn key_text(&self, at: At, key: &Named) -> Expr {
        let text = |parts| at.e(ExprKind::Interp(parts), LTy::Text);
        if !self.keyed {
            return text(vec![Part::Lit("#".into()), Part::Show(at.local(key))]);
        }
        if !matches!(key.1, LTy::Text | LTy::Url | LTy::Token | LTy::Date) {
            return text(vec![Part::Show(at.local(key))]);
        }
        // Alone it would stand there without its quotes: it is shown in a list, whose brackets go.
        let list = at.e(ExprKind::List(vec![at.local(key)]), LTy::list(key.1.clone()));
        let (shown, bind) = at.let_("shown_key", text(vec![Part::Show(list)]));
        let size = at.prim(Prim::TextSize, vec![at.local(&shown)], LTy::Int);
        let rest = at.prim(Prim::TextDrop, vec![at.local(&shown), at.int(1)], LTy::Text);
        let inside = at.prim(Prim::TextTake, vec![rest, at.add(size, -2)], LTy::Text);
        at.value(vec![bind, at.ret(inside)], LTy::Text)
    }

    /// The run of `key` with how it ended, or nothing of it where no key of the program names it.
    fn close(&self, at: At, shared: &Shared<'_>, key: &Named, end: Expr) -> Vec<Stmt> {
        let closed = if self.keyed {
            let journal = self.empty_journal(at, shared);
            let changes = vec![("end", end), ("journal", journal), ("sleeps", at.none(LTy::Time))];
            at.assign(self.at_key(at, key, Vec::new(), self.run.ty()), at.with(&self.run, self.one(at, key), changes))
        } else {
            let all = place(PlaceRoot::State(self.table), Vec::new(), LTy::map(self.key.clone(), self.run.ty()));
            at.mutate(all, Prim::MapRemove, vec![at.local(key)])
        };
        self.drops(at, key).into_iter().chain([closed]).chain(self.moves(at, key)).collect()
    }

    /// `rule (key, reply)`: the run ended well.
    fn well_rule(&self, m: &mut Making<'_>, at: At, shared: &Shared<'_>) -> RuleId {
        let params = [self.key_param(), named("reply", self.result.clone())];
        let mut stmts = Vec::new();
        if self.keyed {
            let (run, bind) = at.let_("run", self.one(at, &params[0]));
            let field = |f| at.field(&self.run, at.local(&run), f);
            // Its tries are counted anew with each start, its attempts are not: only one that failed before is among the dead.
            let failed_before = at.prim(Prim::IntGt, vec![field("attempt"), field("tries")], LTy::Bool);
            let (text, bind_text) = at.let_("text", self.key_text(at, &params[0]));
            let lives = shared.dead.replace(at, &m.lir.rule(self.task).info.qualified, at.local(&text), None);
            stmts.extend([bind, at.when(failed_before, vec![bind_text, lives])]);
        }
        let end = at.variant(&self.end, WELL, vec![at.local(&params[1])]);
        stmts.extend(self.close(at, shared, &params[0], end));
        m.rule(at, &format!("{}_well", self.name), &params, at.value(stmts, LTy::Unit))
    }

    /// `rule (key, error, shown, direct) -> Bool`: an attempt failed with the error of this name, which `shown` writes as
    /// it stands after `fail`. Whether the run ended, too (`README.md`, Tasks, 8 to 12).
    fn failed_rule(&self, m: &mut Making<'_>, at: At, shared: &Shared<'_>, retry: &[Retry]) -> RuleId {
        let params =
            [self.key_param(), named("error", LTy::Text), named("shown", LTy::Text), named("direct", LTy::Bool)];
        let [key, error, shown, direct] = &params;
        let run = named("run", self.run.ty());
        let (_, bind) = at.let_("run", self.one(at, key));
        let field = |f| at.field(&self.run, at.local(&run), f);

        // The clause that counts: the first that names the error or names none.
        let mut clause = at.int(-1);
        for (i, r) in retry.iter().enumerate().rev() {
            clause = match &r.on {
                None => at.int(id32(i)),
                Some(on) => {
                    let is = at.eq(at.local(error), at.e(ExprKind::Text(on.clone()), LTy::Text));
                    at.if_else(is, at.int(id32(i)), clause)
                }
            };
        }
        let (clause, bind_clause) = at.let_("clause", clause);
        let mut own = vec![bind_clause];
        for (i, r) in retry.iter().enumerate() {
            let left = at.prim(Prim::IntLt, vec![field("tries"), at.int(r.tries)], LTy::Bool);
            let again = at.logic(Logic::And, at.eq(at.local(&clause), at.int(id32(i))), left);
            let sleeps = self.wait(at, r.backoff, field("tries")).map_or_else(
                || at.none(LTy::Time),
                |wait| at.some(at.prim(Prim::IntAdd, vec![shared.queue.clock.now(at), wait], LTy::Time)),
            );
            let changes = vec![
                ("attempt", at.add(field("attempt"), 1)),
                ("tries", at.add(field("tries"), 1)),
                ("began", at.none(LTy::Time)),
                ("sleeps", sleeps),
                ("journal", self.empty_journal(at, shared)),
            ];
            let next = at.with(&self.run, at.local(&run), changes);
            let to = self.at_key(at, key, Vec::new(), self.run.ty());
            let writes = self.drops(at, key).into_iter().chain([at.assign(to, next)]).chain(self.moves(at, key));
            own.push(at.when(again, writes.chain([at.ret(at.bool(false))]).collect()));
        }
        own.extend(self.exhausted(at, shared, retry, &clause, field("args")));
        let (text, bind_text) = at.let_("text", self.key_text(at, key));
        let task = &m.lir.rule(self.task).info.qualified;
        let last = vec![
            at.e(ExprKind::Text(task.clone()), LTy::Text),
            at.local(&text),
            field("attempt"),
            at.local(shown),
            shared.queue.clock.now(at),
        ];
        let last = at.record(&shared.dead.shape, last);
        own.extend([bind_text, shared.dead.replace(at, task, at.local(&text), Some(last))]);

        let end = self.close(at, shared, key, at.variant(&self.end, FAILED, Vec::new()));
        let mut stmts = vec![bind, at.when(at.not(at.local(direct)), own)];
        stmts.extend(end);
        stmts.push(at.ret(at.bool(true)));
        m.rule(at, &format!("{}_failed", self.name), &params, at.value(stmts, LTy::Bool))
    }

    /// How long the next attempt waits after the `tries`-th of its run; `None`: it does not.
    fn wait(&self, at: At, backoff: Backoff, tries: Expr) -> Option<Expr> {
        let time = |n| at.e(ExprKind::Int(n), LTy::Time);
        match backoff {
            b if waits_not(b) => None,
            Backoff::None => None,
            Backoff::Fixed(d) => Some(time(d)),
            Backoff::Exponential => {
                // 2^12 s is more than an hour.
                let doubled = at.prim(Prim::IntMin, vec![at.add(tries, -1), at.int(12)], LTy::Int);
                let seconds = at.prim(Prim::IntPow, vec![at.int(2), doubled], LTy::Int);
                let seconds = at.prim(Prim::IntMin, vec![seconds, at.int(3600)], LTy::Int);
                Some(at.prim(Prim::IntMul, vec![seconds, time(SECOND)], LTy::Time))
            }
        }
    }

    /// The call that the run leaves behind: of the clause that counts, else of the first that names one.
    fn exhausted(&self, at: At, shared: &Shared<'_>, retry: &[Retry], clause: &Named, args: Expr) -> Vec<Stmt> {
        let Some(first) = retry.iter().find_map(|r| r.exhausted.as_ref()) else { return Vec::new() };
        let leave = |x: &spec_lang_ir::Exhausted| -> Vec<Stmt> {
            let passed = x.args.iter().flatten().filter_map(|i| self.args.get(*i as usize));
            let passed = passed.map(|(name, _)| at.field(&self.given, args.clone(), name)).collect();
            shared.queue.leave(at, x, passed)
        };
        let mut own = retry.iter().enumerate().filter_map(|(i, r)| Some((i, r.exhausted.as_ref()?)));
        // Only a clause that names another rule than the first needs a test.
        let others: Vec<_> = own.by_ref().filter(|(_, x)| x.rule != first.rule).collect();
        let mut out = leave(first);
        for (i, x) in others {
            let is = at.eq(at.local(clause), at.int(id32(i)));
            let kind = StmtKind::If { cond: is, then: at.block(leave(x)), els: Some(at.block(out)) };
            out = vec![at.s(kind)];
        }
        out
    }
}
