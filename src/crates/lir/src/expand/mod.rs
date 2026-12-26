//! Forms that become ordinary code before anybody prints or runs them: what waits, what falls due, runs of tasks, kept
//! replies and flows, as states, functions and rules of a module `kernel` (`README.md`, In the LIR).
//!
//! | Pass | Takes | Leaves |
//! |---|---|---|
//! | `steps` | bodies of tasks | `Step` and `Look` around what is one, with its site |
//! | `runs` | tasks | a table of runs, and the rules from a start to an end |
//! | `waits` | tasks that call one with a run of its own | who waits for which run, and what its end does to them |
//! | `rows` | `@access` on states | a question before every write of a row, and what a `fn` sees of them |
//! | `flows` | flows | a check after every write that can move one, and a rule for its deadlines |
//! | `replay` | `Rule.replay` of a rule | a rule that keeps replies around one that acts |
//! | `given` | a test behind another item of a `@given` | a rule that puts its end over the world that stands |
//! | `kernel` | events, timers | the queue, and what is ready and due |
//! | `mod` | `Emit`, `Start`, reads of the clock | calls of those rules, reads of those states |

mod flows;
mod given;
mod index;
mod kernel;
mod lanes;
mod make;
mod replay;
mod rows;
mod runs;
mod steps;
mod waits;

use crate::eval::{Env, Machine, show::show};
use crate::node::*;
use crate::program::*;
use crate::rewrite::{self, Rewrite, inside, statements};
use crate::{LTy, walk};
use kernel::Clock;
use make::{At, Cases, Making, id32, named};
use spec_lang_diag::Diag;
use spec_lang_ir::{EngineOp, EventId, FlowId, FnId, ModuleId, RuleId, RuleKind};
use spec_lang_syntax::Span;
use std::collections::BTreeSet;

/// A rule that a timer calls: `next(after, args..)` is its first time later than `after`.
#[derive(Clone, Debug)]
pub struct Tick {
    pub rule: RuleId,
    pub next: FnId,
    pub args: Vec<Expr>,
    /// Its trigger, `every`.
    pub word: String,
    /// [`crate::program::Timer::timeless`].
    pub timeless: bool,
}

/// Makes ordinary code of every form above. What a program has no meaning for yet is refused at its place. `has_app`: the
/// program has an app, whose tasks may wait for a call to the outside.
pub fn expand(lir: &mut Lir, ticks: Vec<Tick>, has_app: bool) -> Result<(), Vec<Diag>> {
    let waits = waits(lir, &ticks);
    let names = called(lir, &ticks).map_err(|d| vec![d])?;
    let asks = !lir.flows.is_empty() || !lir.rows.is_empty() || lir.rules.iter().any(|r| r.replay.is_some());
    if !waits && !asks && !given::is_joined(lir) {
        return Ok(());
    }
    let module = ModuleId(id32(lir.modules.len()));
    // A program may have a module of this name, and two declarations never share a qualified one.
    let mut name = "kernel".to_string();
    while lir.modules.iter().any(|m| m.name == name) {
        name.push('_');
    }
    lir.modules.push(Module { id: module, name, path: String::new(), vocabularies: Vec::new() });
    let mut m = Making::new(lir, module, has_app);
    trace_calls(m.lir, &ticks);
    rows::make(&mut m);
    let sites = steps::mark(&mut m)?;
    if !waits {
        let mut places = flows::make(&mut m, None)?;
        flows::guard_writes(&mut m, &mut places);
        let replies = replay::split(&mut m);
        given::join(&mut m, &replies);
        return Ok(());
    }

    let at = m.at(nowhere(), "kernel");
    let clock = Clock::make(&mut m, at);
    let queue = kernel::Queue::make(&mut m, at, clock);
    let waited = runs::Waited::make(&mut m, at, &sites.awaits);
    let waits = sites.gives.len();
    let entry = entry(&mut m, at, sites.gives, waited.as_ref());
    let dead = runs::Dead::make(&mut m, at);
    // One that is told for whom it is done is only called, and has no run.
    let is_started = |r: &Rule| r.kind == RuleKind::Task && r.on_behalf.is_none();
    let tasks: Vec<RuleId> =
        (0..).map(RuleId).zip(&m.lir.rules).filter(|(_, r)| is_started(r)).map(|(id, _)| id).collect();
    let facts = runs::facts(&mut m, at);
    let turn = kernel::turn(&mut m, at, &tasks);
    // Where no task has runs none may go on, and a state for it would be a part of every store.
    let awake = (!tasks.is_empty()).then(|| index::Awake::make(&mut m, at, turn.clone()));
    let shared = runs::Shared { queue: &queue, awake: awake.as_ref(), dead: &dead, entry, waits, waited, facts };
    let mut runs: Vec<runs::Runs> = tasks.into_iter().zip(1..).map(|t| runs::make(&mut m, t, &shared)).collect();
    waits::make(&mut m, &shared, &sites.awaits, &mut runs);
    let index = index::index(&mut m, at, &shared, &runs);
    let entry = shared.entry.id;
    let mut places = flows::make(&mut m, Some(&clock))?;
    flows::guard_writes(&mut m, &mut places);
    let replies = replay::split(&mut m);
    let emits = queue.emits(&mut m);
    let starts = runs.iter().map(|r| (r.task, r.start, m.lir.rule(r.start).result.clone())).collect();
    let mut calls = Calls { emits, starts, clock, dead };
    rewrite::program(m.lir, &mut calls);
    let expired: Vec<_> = places.iter().filter_map(|p| Some((p.flow, p.expire?))).collect();
    let made = kernel::make(&mut m, at, &queue, (runs, awake.as_ref(), &turn), &places, (ticks, names, index), entry);
    let kernel = Kernel { sites: sites.at, ..made };
    for r in m.lir.rules.iter_mut().filter(|r| r.kind == RuleKind::Task) {
        (r.replay, r.task) = (None, None);
    }
    let crash = kernel.crash;
    m.lir.kernel = Some(kernel);
    given::join(&mut m, &replies);
    let Lir { laws, rules, .. } = lir;
    laws.iter_mut().for_each(|l| trace_steps(l, rules, &expired, crash));
    Ok(())
}

/// What a store calls each timer: `remind.ring every(1s)`, its rule and its trigger with the value of each argument, so a
/// constant and its value are one, and another value is another timer. Of several that are alike in all that, the second is
/// `remind.ring every(1s) 2`.
fn called(lir: &Lir, ticks: &[Tick]) -> Result<Vec<String>, Diag> {
    let mut m = Machine::nowhere(lir);
    let mut names: Vec<String> = Vec::new();
    for t in ticks {
        let info = &lir.rule(t.rule).info;
        let args: Result<Vec<String>, _> =
            t.args.iter().map(|a| m.eval(&mut Env::default(), a).map(|v| show(lir, &v))).collect();
        let args = args.map_err(|_| Diag::unsupported(info.span, format!("`{}` of what has no value", t.word)))?;
        let name = format!("{} {}({})", info.qualified, t.word, args.join(", "));
        let alike = |n: &&String| **n == name || n.strip_prefix(&name).is_some_and(|rest| rest.starts_with(' '));
        let before = names.iter().filter(alike).count();
        names.push(if before == 0 { name } else { format!("{name} {}", before + 1) });
    }
    Ok(names)
}

/// Whether something of the program waits, falls due, reads the clock or takes from chance, or a law speaks of a crash.
fn waits(lir: &Lir, ticks: &[Tick]) -> bool {
    let mut engine = false;
    walk::program_exprs(lir, &mut |e| engine |= matches!(e.kind, ExprKind::Engine { .. }));
    let deadline = lir.flows.iter().flat_map(|f| &f.edges).any(|e| e.after.is_some());
    let task = lir.rules.iter().any(|r| r.kind == RuleKind::Task);
    let crash = lir.laws.iter().any(|l| l.crash);
    engine || deadline || task || crash || !ticks.is_empty() || !lir.events.is_empty()
}

fn nowhere() -> Span {
    Span { file: spec_lang_syntax::FileId(0), lo: 0, hi: 0 }
}

/// What a journal keeps: one variant for each site, which holds the value or the failure; which run a call waits for, where
/// one can; and the time a block began.
fn entry(m: &mut Making<'_>, at: At, sites: Vec<LTy>, waited: Option<&runs::Waited>) -> Cases {
    let gave = |t: LTy| vec![named("gave", LTy::Outcome(Box::new(t)))];
    let mut variants: Vec<_> = sites.into_iter().enumerate().map(|(i, t)| (format!("Site{i}"), gave(t))).collect();
    variants.extend(waited.map(|w| ("Waits".into(), vec![named("site", LTy::Int), named("on", w.ty())])));
    variants.push(("Since".into(), vec![named("at", LTy::Time)]));
    m.sum(at, "Entry", variants)
}

/// Every `emit`, `start` and read of the kernel, once its rules and states are there.
struct Calls {
    emits: Vec<RuleId>,
    /// The task, the rule that starts it, and what that gives.
    starts: Vec<(RuleId, RuleId, LTy)>,
    clock: Clock,
    dead: runs::Dead,
}

impl Rewrite for Calls {
    fn expr(&mut self, e: &mut Expr) {
        // Whoever waits for the run takes what the start gave.
        if let ExprKind::Await { start, .. } = &mut e.kind
            && let ExprKind::Start { task, args } = &mut start.kind
            && let Some((_, rule, gives)) = self.starts.iter().find(|(t, _, _)| t == task)
        {
            start.ty = gives.clone();
            start.kind = ExprKind::CallRule { rule: *rule, args: std::mem::take(args) };
        }
        inside(e, self);
        let at = At { span: e.span, via: e.via };
        match &mut e.kind {
            ExprKind::Emit { event, args } => {
                e.kind = ExprKind::CallRule { rule: self.emits[event.index()], args: std::mem::take(args) };
            }
            ExprKind::Start { task, args } => {
                let Some((_, rule, gives)) = self.starts.iter().find(|(t, _, _)| t == task) else { return };
                let call = at.e(ExprKind::CallRule { rule: *rule, args: std::mem::take(args) }, gives.clone());
                *e = at.value(vec![at.s(StmtKind::Expr(call))], LTy::Unit);
            }
            ExprKind::Engine { op: EngineOp::ClockNow, .. } => *e = self.clock.now(at),
            ExprKind::Engine { op: EngineOp::TasksDead, .. } => *e = self.dead.read(at),
            _ => {}
        }
    }
}

/// The events that the bodies of these rules emit themselves.
fn emitted<'a>(rules: impl Iterator<Item = &'a Rule>) -> BTreeSet<EventId> {
    let mut found = BTreeSet::new();
    for e in rules.filter_map(|r| r.body.expr()) {
        walk::exprs(e, &mut |x| {
            if let ExprKind::Emit { event, .. } = &x.kind {
                found.insert(*event);
            }
        });
    }
    found
}

/// What a trace of each law does by itself is not what it calls: a timer's rule fires, a listener hears.
fn trace_calls(lir: &mut Lir, ticks: &[Tick]) {
    let timer = |r: &RuleId| ticks.iter().any(|t| t.rule == *r);
    let hears = |lir: &Lir, events: &BTreeSet<EventId>, r: &RuleId| {
        events.iter().any(|e| lir.event(*e).listeners.iter().any(|l| l.rule == *r))
    };
    let all = emitted(lir.rules.iter());
    for i in 0..lir.laws.len() {
        let law = &lir.laws[i];
        let some = emitted(law.caused.iter().map(|r| lir.rule(*r)));
        let traced = law.traced.iter().filter(|r| !timer(r) && !hears(lir, &some, r)).copied().collect();
        let fires = law.traced.iter().filter(|r| timer(r)).copied().collect();
        let begins = |r: &&RuleId| lir.rule(**r).kind == RuleKind::Rule && !timer(r) && !hears(lir, &all, r);
        let start_rules = law.start_rules.iter().filter(begins).copied().collect();
        let law = &mut lir.laws[i];
        (law.traced, law.fires, law.start_rules) = (traced, fires, start_rules);
    }
}

/// The deadlines of the flows a law traces, and a crash, are calls that a step of it can be of.
fn trace_steps(law: &mut Law, rules: &[Rule], expired: &[(FlowId, RuleId)], crash: Option<RuleId>) {
    let traced = |f: &FlowId| law.deadlines.iter().any(|(g, _)| f == g);
    let mut new: Vec<RuleId> = expired.iter().filter(|(f, _)| traced(f)).map(|(_, r)| *r).collect();
    new.extend(crash.filter(|r| law.crash && !law.caused.contains(r)));
    if new.is_empty() {
        return;
    }
    let old = law.caused.clone();
    law.caused.extend(&new);
    let mut retype = Retype { old: &old, all: &law.caused, new: &new, rules };
    law.params.iter_mut().for_each(|p| retype.ty(&mut p.ty));
    retype.expr(&mut law.body);
}

/// The types over the calls of a trace, in the body of a law, when there are more of them.
struct Retype<'a> {
    old: &'a [RuleId],
    all: &'a [RuleId],
    new: &'a [RuleId],
    rules: &'a [Rule],
}

impl Retype<'_> {
    fn ty(&self, t: &mut LTy) {
        match t {
            LTy::Event(rs) | LTy::Reply(rs) | LTy::Step(rs) | LTy::Trace(rs) if rs == self.old => {
                *rs = self.all.to_vec();
            }
            LTy::Option(t)
            | LTy::List(t)
            | LTy::Array(t, _)
            | LTy::Atomic(t)
            | LTy::Set(t)
            | LTy::Range(t)
            | LTy::Outcome(t) => self.ty(t),
            LTy::Map(k, v) => {
                self.ty(k);
                self.ty(v);
            }
            LTy::Tuple(ts) => ts.iter_mut().for_each(|t| self.ty(t)),
            LTy::Func(ps, r) => {
                ps.iter_mut().for_each(|t| self.ty(t));
                self.ty(r);
            }
            _ => {}
        }
    }

    fn pattern(&self, p: &mut Pat) {
        for step in &mut p.steps {
            if let PatStep::Bind { ty, .. } = step {
                self.ty(ty);
            }
        }
    }
}

impl Rewrite for Retype<'_> {
    fn expr(&mut self, e: &mut Expr) {
        self.ty(&mut e.ty);
        match &mut e.kind {
            ExprKind::Lambda(l) => {
                l.params.iter_mut().chain(&mut l.captures).for_each(|(_, t)| self.ty(t));
                self.ty(&mut l.result);
            }
            ExprKind::Is { pat, .. } => self.pattern(pat),
            ExprKind::Match { arms, .. } => arms.iter_mut().for_each(|a| self.pattern(&mut a.pat)),
            ExprKind::EventArg { recv, name, by_rule } if matches!(&recv.ty, LTy::Event(rs) if rs == self.old) => {
                let place = |r: &RuleId| self.rules[r.index()].params.iter().position(|p| p.name == *name).map(id32);
                by_rule.extend(self.new.iter().map(|r| (*r, place(r))));
            }
            _ => {}
        }
        inside(e, self);
    }

    fn block(&mut self, b: &mut Block) {
        self.ty(&mut b.ty);
        for s in &mut b.stmts {
            match &mut s.kind {
                StmtKind::Let { ty, .. } | StmtKind::For { ty, .. } => self.ty(ty),
                StmtKind::Match { arms, .. } => arms.iter_mut().for_each(|a| self.pattern(&mut a.pat)),
                _ => {}
            }
        }
        statements(b, self);
    }
}

/// Every name a body gives to a local.
fn local_names(lir: &Lir) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let params = |ps: &[Param]| ps.iter().map(|p| p.name.clone()).collect::<Vec<_>>();
    lir.fns.iter().for_each(|f| names.extend(params(&f.params)));
    lir.rules.iter().for_each(|r| names.extend(params(&r.params)));
    lir.events.iter().for_each(|e| names.extend(params(&e.params)));
    walk::program_exprs(lir, &mut |e| {
        match &e.kind {
            ExprKind::Lambda(l) => names.extend(l.params.iter().map(|(n, _)| n.clone())),
            ExprKind::Match { arms, .. } => arms.iter().for_each(|a| names.extend(bound(&a.pat))),
            ExprKind::Is { pat, .. } => names.extend(bound(pat)),
            _ => {}
        }
        walk::block_stmts(e, &mut |s| match &s.kind {
            StmtKind::Let { name, .. } | StmtKind::For { var: name, .. } => {
                names.insert(name.clone());
            }
            StmtKind::Match { arms, .. } => arms.iter().for_each(|a| names.extend(bound(&a.pat))),
            _ => {}
        });
    });
    names
}

fn bound(p: &Pat) -> Vec<String> {
    let name = |s: &PatStep| match s {
        PatStep::Bind { name, .. } => Some(name.clone()),
        _ => None,
    };
    p.steps.iter().filter_map(name).collect()
}
