//! Which parts of a task's body are steps and which are looks (`README.md`, Tasks, 3 to 6): each gets the number of its
//! site, which says what type its entry in a journal has.

use super::make::{At, Making, Named, id32};
use crate::facts::Facts;
use crate::node::*;
use crate::program::*;
use crate::rewrite::{Rewrite, inside};
use crate::{LTy, walk};
use spec_lang_diag::Diag;
use spec_lang_ir::{EngineOp, Over, RuleId, RuleKind};
use std::collections::{BTreeMap, BTreeSet};

/// The sites of every task, by their number.
#[derive(Default)]
pub(super) struct Sites {
    /// What each gives.
    pub(super) gives: Vec<LTy>,
    /// [`Kernel::sites`].
    pub(super) at: Vec<(RuleId, u32)>,
    /// Those that wait for a run, and the task it is of.
    pub(super) awaits: BTreeMap<u32, RuleId>,
}

/// Marks the steps of every task.
pub(super) fn mark(m: &mut Making<'_>) -> Result<Sites, Vec<Diag>> {
    let refused: Vec<Diag> = m.lir.rules.iter().filter(|r| r.kind == RuleKind::Task).filter_map(refused).collect();
    if !refused.is_empty() {
        return Err(refused);
    }
    let kept = m.unused("kept");
    let facts = Facts::of(m.lir);
    let called = m.lir.rules.iter().map(Called::of).collect();
    let outside = m.lir.handlers.iter().map(|h| h.ops.iter().map(|o| o.kind == OpKind::Task).collect()).collect();
    let mut marks = Marks { facts, called, outside, sites: Sites::default(), kept, names: 0 };
    for (id, r) in (0..).map(RuleId).zip(&mut m.lir.rules) {
        if r.kind == RuleKind::Task {
            let first = marks.sites.gives.len();
            // A guard is asked as one thing. Defaults and the key are evaluated by the start, before there is a run.
            r.guards.iter_mut().for_each(|g| marks.look(&mut g.cond));
            if let Some(body) = r.body.expr_mut() {
                marks.expr(body);
            }
            let own = id32(marks.sites.gives.len() - first);
            marks.sites.at.extend((0..own).map(|n| (id, n)));
        }
    }
    Ok(marks.sites)
}

/// What nobody has a meaning for: an end without its result.
fn refused(task: &Rule) -> Option<Diag> {
    let stops = task.budget.within.is_some_and(|w| w.over == Over::Stop);
    let what = "`@within(.., over: stop)` of a task with a result, which a stopped run does not have";
    (stops && task.result != LTy::Unit).then(|| Diag::unsupported(task.info.span, what))
}

/// What a call by a task is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Called {
    /// Of a rule: a step.
    Rule,
    /// Of a task whose steps are the caller's.
    Task,
    /// Of a task that has a run of its own: a step that waits for its end.
    Run,
}

impl Called {
    fn of(r: &Rule) -> Called {
        match r.kind {
            RuleKind::Rule => Called::Rule,
            RuleKind::Task if r.has_own_run() => Called::Run,
            RuleKind::Task => Called::Task,
        }
    }
}

/// `run.attempt`, `run.due`, `run.key`.
pub(super) fn is_of_a_run(e: &Expr) -> bool {
    matches!(e.kind, ExprKind::Engine { op, .. } if op.is_of_a_run())
}

struct Marks {
    facts: Facts,
    called: Vec<Called>,
    /// By handler and operation: whether it is a call to the outside.
    outside: Vec<Vec<bool>>,
    sites: Sites,
    kept: String,
    names: u32,
}

impl Marks {
    fn is_step(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::CallRule { rule, .. } => self.called[rule.index()] != Called::Task,
            ExprKind::Start { .. } => true,
            ExprKind::Effect { handler, op, .. } => self.outside[handler.index()][*op as usize],
            ExprKind::Engine { op, .. } => {
                matches!(op, EngineOp::ClockNow | EngineOp::IdFresh | EngineOp::RandomInt | EngineOp::RandomToken)
            }
            _ => false,
        }
    }

    /// A step, a block, or a task whose steps are of this run.
    fn has_steps(&self, e: &Expr) -> bool {
        let mut found = false;
        walk::exprs(e, &mut |x| {
            let task = matches!(&x.kind, ExprKind::CallRule { rule, .. } if self.called[rule.index()] == Called::Task);
            found |= task || self.is_step(x) || matches!(x.kind, ExprKind::All { .. } | ExprKind::Race { .. });
        });
        found
    }

    /// Makes a look of it, when it can give another value in another pass.
    fn look(&mut self, e: &mut Expr) {
        // What a body asks of its run is the same in every pass.
        let is_the_same = matches!(e.kind, ExprKind::Lambda(_)) || is_of_a_run(e);
        if is_the_same || !self.facts.expr(e).needs_machine() {
            return;
        }
        let at = At { span: e.span, via: e.via };
        let site = self.site(&e.ty);
        let value = std::mem::replace(e, at.unit());
        let ty = value.ty.clone();
        *e = at.e(ExprKind::Look { site, value: Box::new(value) }, ty);
    }

    fn site(&mut self, gives: &LTy) -> u32 {
        self.sites.gives.push(gives.clone());
        id32(self.sites.gives.len() - 1)
    }

    /// `f(g(x), 1)` as `{ let kept = g(x); return step f(kept, 1); }`: an argument is evaluated in every pass, a step in
    /// one.
    fn step(&mut self, e: &mut Expr) {
        let at = At { span: e.span, via: e.via };
        let mut before = Vec::new();
        let args: Vec<&mut Expr> = match &mut e.kind {
            ExprKind::CallRule { args, .. } | ExprKind::Start { args, .. } => args.iter_mut().flatten().collect(),
            ExprKind::Effect { args, .. } | ExprKind::Engine { args, .. } => args.iter_mut().collect(),
            _ => Vec::new(),
        };
        for a in args {
            if matches!(a.kind, ExprKind::Local(_) | ExprKind::Int(_) | ExprKind::Text(_) | ExprKind::Bool(_)) {
                continue;
            }
            self.expr(a);
            self.names += 1;
            let name: Named = (format!("{}{}", self.kept, self.names), a.ty.clone());
            let value = std::mem::replace(a, at.local(&name));
            before.push(at.let_(&name.0, value).1);
        }
        let ty = e.ty.clone();
        let site = self.site(&ty);
        let call = std::mem::replace(e, at.unit());
        let step = match call.kind {
            // What starts it is not made yet (`super::Calls`).
            ExprKind::CallRule { rule: task, args } if self.called[task.index()] == Called::Run => {
                self.sites.awaits.insert(site, task);
                let start = Box::new(Expr { kind: ExprKind::Start { task, args }, ..at.unit() });
                ExprKind::Await { site, task, start }
            }
            _ => ExprKind::Step { site, call: Box::new(call) },
        };
        let step = at.e(step, ty.clone());
        *e = if before.is_empty() {
            step
        } else {
            before.push(at.ret(step));
            at.value(before, ty)
        };
    }
}

/// The sites at which `e` can come to wait for a run, those of the tasks that it calls and whose steps are its own too.
pub(super) fn awaits(lir: &Lir, e: &Expr) -> BTreeSet<u32> {
    let mut found = BTreeSet::new();
    every(lir, e, &mut |x| found.extend(if let ExprKind::Await { site, .. } = &x.kind { Some(*site) } else { None }));
    found
}

/// Whether `e` can come to wait for a run until some time: in a `race` with a `timeout`.
pub(super) fn waits_until(lir: &Lir, e: &Expr) -> bool {
    let mut found = false;
    every(lir, e, &mut |x| {
        if let ExprKind::Race { branches, timeout: Some(_), .. } = &x.kind {
            found |= branches.iter().any(|b| !awaits(lir, b).is_empty());
        }
    });
    found
}

/// Whether a pass over the task can come to a call to the outside, and to a `race` with a timeout.
pub(super) fn asks_and_races(lir: &Lir, task: &Rule) -> (bool, bool) {
    let (mut asks, mut races) = (false, false);
    for e in task.guards.iter().map(|g| &g.cond).chain(task.body.expr()) {
        every(lir, e, &mut |x| match &x.kind {
            ExprKind::Race { timeout: Some(_), .. } => races = true,
            ExprKind::Effect { handler, op, .. } => {
                let op = lir.handler(*handler).ops.get(*op as usize);
                asks |= op.is_some_and(|o| o.kind == OpKind::Task);
            }
            _ => {}
        });
    }
    (asks, races)
}

/// Every expression in `e` and in the tasks whose steps are its own.
fn every<'l>(lir: &'l Lir, e: &'l Expr, f: &mut dyn FnMut(&'l Expr)) {
    let (mut seen, mut todo) = (BTreeSet::new(), vec![e]);
    while let Some(e) = todo.pop() {
        walk::exprs(e, &mut |x| {
            f(x);
            if let ExprKind::CallRule { rule, .. } = &x.kind
                && lir.rule(*rule).kind == RuleKind::Task
                && seen.insert(*rule)
            {
                todo.extend(lir.rule(*rule).body.expr());
            }
        });
    }
}

impl Rewrite for Marks {
    fn expr(&mut self, e: &mut Expr) {
        if self.is_step(e) {
            self.step(e);
        } else if let ExprKind::All { .. } | ExprKind::Race { .. } = &e.kind {
            let number = self.site(&e.ty);
            if let ExprKind::All { site, .. } | ExprKind::Race { site, .. } = &mut e.kind {
                *site = number;
            }
            inside(e, self);
        } else if self.has_steps(e) {
            inside(e, self);
        } else {
            self.look(e);
        }
    }
}
