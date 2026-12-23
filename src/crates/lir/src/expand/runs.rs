//! The runs of a task, by key, and the rules that take one from its start to its end (`README.md`, Tasks).

use super::kernel::{Queue, upper};
use super::make::{At, Cases, Making, Named, Shape, all_of, flat, id32, is_whole_call, named, place, step};
use crate::node::*;
use crate::program::*;
use crate::{LTy, Lir, Prim};
use spec_lang_ir::{Backoff, FnId, RuleId, StateId, TypeId};

/// The variants of what a run came to.
const LIVE: usize = 0;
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
    keyed: bool,
    /// Whether an attempt can wait for a backoff.
    pub(super) sleeps: bool,
    args: Vec<Named>,
    result: LTy,
    pub(super) run: Shape,
    end: Cases,
    started: Cases,
    table: StateId,
    pub(super) start: RuleId,
    began: RuleId,
    noted: FnId,
    note: RuleId,
    wake: RuleId,
    well: RuleId,
    failed: RuleId,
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
    pub(super) dead: &'a Dead,
    /// The sum of what a step can give, one variant for each site.
    pub(super) entry: TypeId,
}

pub(super) fn make(m: &mut Making<'_>, task: RuleId, shared: &Shared<'_>) -> Runs {
    let at = m.at(m.lir.rule(task).info.span, "task");
    let d = m.lir.rule(task);
    let name = flat(&d.info);
    let args: Vec<Named> = d.params.iter().map(|p| (p.name.clone(), p.ty.clone())).collect();
    let result = d.result.clone();
    let key_of = d.replay.as_ref().map(|r| r.key.clone());
    let retry = d.task.as_ref().map(|t| t.retry.clone()).unwrap_or_default();
    let key = key_of.as_ref().map_or(LTy::Int, |k| k.ty.clone());

    let end = m.sum(
        at,
        &format!("{}End", upper(&name)),
        vec![
            ("Live".into(), Vec::new()),
            ("Well".into(), vec![named("reply", result.clone())]),
            ("Failed".into(), Vec::new()),
        ],
    );
    let journal = LTy::map(LTy::list(LTy::Int), LTy::Named(shared.entry));
    let fields = vec![
        named("number", LTy::Int),
        named("key", key.clone()),
        named("args", all_of(args.iter().map(|(_, t)| t.clone()).collect())),
        named("attempt", LTy::Int),
        named("tries", LTy::Int),
        named("began", LTy::option(LTy::Time)),
        named("sleeps", LTy::option(LTy::Time)),
        named("journal", journal),
        named("end", end.ty()),
    ];
    let run = m.record(at, &format!("{}Run", upper(&name)), fields);
    let started = m.sum(
        at,
        &format!("{}Started", upper(&name)),
        vec![
            ("Began".into(), vec![named("key", key.clone())]),
            ("Joined".into(), Vec::new()),
            ("Known".into(), vec![named("reply", result.clone())]),
        ],
    );
    let table = m.state(at, &format!("{name}_runs"), LTy::map(key.clone(), run.ty()), None);
    let mut runs = Runs {
        task,
        keyed: key_of.is_some(),
        sleeps: retry.iter().any(|r| !waits_not(r.backoff)),
        name,
        key,
        args,
        result,
        run,
        end,
        started,
        table,
        start: RuleId(0),
        began: RuleId(0),
        noted: FnId(0),
        note: RuleId(0),
        wake: RuleId(0),
        well: RuleId(0),
        failed: RuleId(0),
    };
    runs.start = runs.start_rule(m, at, shared, key_of);
    runs.began = runs.change(m, at, "began", |at, _| (Vec::new(), "began", at.some(shared.queue.clock.now(at))));
    runs.wake = runs.change(m, at, "wake", |at, _| (Vec::new(), "sleeps", at.none(LTy::Time)));
    runs.noted = runs.noted_fn(m, at, shared);
    runs.note = runs.note_rule(m, at, shared);
    runs.well = runs.well_rule(m, at, shared);
    runs.failed = runs.failed_rule(m, at, shared, &retry);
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
        start: r.start,
        began: r.began,
        noted: r.noted,
        note: r.note,
        wake: r.wake,
        well: r.well,
        failed: r.failed,
    }
}

impl Runs {
    fn all(&self, at: At) -> Expr {
        at.state(self.table, &LTy::map(self.key.clone(), self.run.ty()))
    }

    fn one(&self, at: At, key: &Named) -> Expr {
        at.prim(Prim::MapIndex, vec![self.all(at), at.local(key)], self.run.ty())
    }

    fn at_key(&self, at: At, key: &Named, rest: Vec<PlaceStep>, ty: LTy) -> Place {
        let path = std::iter::once(PlaceStep::MapKey(at.local(key))).chain(rest).collect();
        place(PlaceRoot::State(self.table), path, ty)
    }

    fn key_param(&self) -> Named {
        named("key", self.key.clone())
    }

    /// `for run in runs.values { body }`.
    pub(super) fn each(&self, at: At, body: impl FnOnce(&Named, &Runs) -> Vec<Stmt>) -> Stmt {
        let run = named("run", self.run.ty());
        let all = at.prim(Prim::MapValues, vec![self.all(at)], LTy::list(self.run.ty()));
        at.for_(&run, all, body(&run, self))
    }

    /// The runs that live are gone.
    pub(super) fn forget(&self, at: At) -> Stmt {
        let all = place(PlaceRoot::State(self.table), Vec::new(), LTy::map(self.key.clone(), self.run.ty()));
        self.each(at, |run, me| {
            let field = |f| at.field(&me.run, at.local(run), f);
            let gone = at.mutate(all, Prim::MapRemove, vec![field("key")]);
            vec![at.when(me.is(at, field("end"), LIVE), vec![gone])]
        })
    }

    /// It has not ended and waits for no backoff.
    pub(super) fn awake(&self, lir: &Lir, at: At, run: &Named) -> Expr {
        let sleeps = at.field(&self.run, at.local(run), "sleeps");
        let awake = at.if_some(lir.option_type, sleeps, "until", at.bool(false), at.bool(true));
        at.logic(Logic::And, self.is(at, at.field(&self.run, at.local(run), "end"), LIVE), awake)
    }

    fn is(&self, at: At, end: Expr, tag: usize) -> Expr {
        let of = |x| at.bool(x == tag);
        at.choose(end, (LIVE..=FAILED).map(|x| at.arm(&self.end, x, |_| of(x))).collect())
    }

    /// A rule of the key that writes one field of the run.
    fn change<'n>(
        &self,
        m: &mut Making<'_>,
        at: At,
        name: &str,
        what: impl FnOnce(At, &[Named]) -> (Vec<Named>, &'n str, Expr),
    ) -> RuleId {
        let key = self.key_param();
        let (more, field, value) = what(at, &[]);
        let to = self.at_key(at, &key, vec![step(&self.run, field)], value.ty.clone());
        let params: Vec<Named> = std::iter::once(key).chain(more).collect();
        let body = at.value(vec![at.assign(to, value)], LTy::Unit);
        m.rule(at, &format!("{}_{name}", self.name), &params, body)
    }

    /// `rule (the task's parameters) -> Started`: what a start is (`README.md`, Tasks, 1).
    fn start_rule(&self, m: &mut Making<'_>, at: At, shared: &Shared<'_>, key_of: Option<Expr>) -> RuleId {
        let q = shared.queue;
        let keyed = key_of.is_some();
        let is_whole = key_of.as_ref().is_some_and(|key| is_whole_call(key, &self.args));
        let [key, known, old] = ["run_key", "known", "old"].map(|n| m.unused(n));
        let (key, bind) = at.let_(&key, key_of.unwrap_or_else(|| q.count(at, "starts")));
        let args = at.all_of(at.locals(&self.args));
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
            let joined = || at.variant(&self.started, JOINED, Vec::new());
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
        let run = vec![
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
        let run = at.record(&self.run, run);
        stmts.push(at.assign(self.at_key(at, &key, Vec::new(), self.run.ty()), run));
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
        at.e(ExprKind::MapOf(Vec::new()), LTy::map(LTy::list(LTy::Int), LTy::Named(shared.entry)))
    }

    /// `fn (key, path) -> Option[Entry]`.
    fn noted_fn(&self, m: &mut Making<'_>, at: At, shared: &Shared<'_>) -> FnId {
        let params = [self.key_param(), named("path", LTy::list(LTy::Int))];
        let journal = at.field(&self.run, self.one(at, &params[0]), "journal");
        let body = at.prim(Prim::MapGet, vec![journal, at.local(&params[1])], LTy::option(LTy::Named(shared.entry)));
        m.func(at, &format!("{}_noted", self.name), &params, body)
    }

    /// `rule (key, path, entry)`.
    fn note_rule(&self, m: &mut Making<'_>, at: At, shared: &Shared<'_>) -> RuleId {
        let entry = named("entry", LTy::Named(shared.entry));
        let params = [self.key_param(), named("path", LTy::list(LTy::Int)), entry];
        let path = vec![step(&self.run, "journal"), PlaceStep::MapKey(at.local(&params[1]))];
        let to = self.at_key(at, &params[0], path, params[2].1.clone());
        let body = at.value(vec![at.assign(to, at.local(&params[2]))], LTy::Unit);
        m.rule(at, &format!("{}_note", self.name), &params, body)
    }

    /// The key as text: `tasks.dead` says it so.
    fn key_text(&self, at: At, key: &Named) -> Expr {
        let mut parts = vec![Part::Show(at.local(key))];
        if !self.keyed {
            parts.insert(0, Part::Lit("#".into()));
        }
        at.e(ExprKind::Interp(parts), LTy::Text)
    }

    /// The run of `key` with how it ended, or nothing of it where no key of the program names it.
    fn close(&self, at: At, shared: &Shared<'_>, key: &Named, end: Expr) -> Stmt {
        if !self.keyed {
            let all = place(PlaceRoot::State(self.table), Vec::new(), LTy::map(self.key.clone(), self.run.ty()));
            return at.mutate(all, Prim::MapRemove, vec![at.local(key)]);
        }
        let changes = vec![("end", end), ("journal", self.empty_journal(at, shared)), ("sleeps", at.none(LTy::Time))];
        at.assign(self.at_key(at, key, Vec::new(), self.run.ty()), at.with(&self.run, self.one(at, key), changes))
    }

    /// `rule (key, reply)`: the run ended well.
    fn well_rule(&self, m: &mut Making<'_>, at: At, shared: &Shared<'_>) -> RuleId {
        let params = [self.key_param(), named("reply", self.result.clone())];
        let mut stmts = Vec::new();
        if self.keyed {
            let (text, bind) = at.let_("text", self.key_text(at, &params[0]));
            stmts.extend([bind, shared.dead.replace(at, &m.lir.rule(self.task).info.qualified, at.local(&text), None)]);
        }
        let end = at.variant(&self.end, WELL, vec![at.local(&params[1])]);
        stmts.push(self.close(at, shared, &params[0], end));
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
            own.push(at.when(again, vec![at.assign(to, next), at.ret(at.bool(false))]));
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
        let stmts = vec![bind, at.when(at.not(at.local(direct)), own), end, at.ret(at.bool(true))];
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
            let given: Vec<Named> =
                (0..).zip(&self.args).map(|(i, (_, t)): (u32, _)| named(&format!("given{i}"), t.clone())).collect();
            // One that takes its default is refused before (`super::steps`).
            let passed = x.args.iter().flatten().filter_map(|i| given.get(*i as usize)).map(|p| at.local(p)).collect();
            let call = shared.queue.leave(at, x.rule, passed).into_iter().collect();
            with_args(at, &given, args.clone(), call)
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

/// The statements with these locals, from the arguments of a run.
fn with_args(at: At, names: &[Named], args: Expr, stmts: Vec<Stmt>) -> Vec<Stmt> {
    match names {
        [] => stmts,
        [one] => std::iter::once(at.let_(&one.0, args).1).chain(stmts).collect(),
        many => {
            let bind = |(i, (name, ty)): (u32, &Named)| PatStep::Bind {
                name: name.clone(),
                path: vec![PathStep::TupleItem(i)],
                ty: ty.clone(),
            };
            let pat = Pat { steps: (0..).zip(many).map(bind).collect() };
            let arm = Arm { pat, value: at.value(stmts, LTy::Unit) };
            vec![at.s(StmtKind::Expr(at.choose(args, vec![arm])))]
        }
    }
}
