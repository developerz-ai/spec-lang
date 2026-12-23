//! Which parts of a task's body are steps and which are looks (`README.md`, Tasks, 3 to 6): each gets the number of its
//! site, which says what type its entry in a journal has.

use super::make::{At, Making, Named, id32};
use crate::facts::Facts;
use crate::node::*;
use crate::program::*;
use crate::rewrite::{Rewrite, inside};
use crate::{LTy, walk};
use spec_lang_diag::Diag;
use spec_lang_ir::{EngineOp, Over, RuleKind};

/// Marks the steps of every task. What each site gives, by its number.
pub(super) fn mark(m: &mut Making<'_>) -> Result<Vec<LTy>, Vec<Diag>> {
    let refused: Vec<Diag> =
        m.lir.rules.iter().filter(|r| r.kind == RuleKind::Task).flat_map(|r| refused(m.lir, r)).collect();
    if !refused.is_empty() {
        return Err(refused);
    }
    let kept = m.unused("kept");
    let facts = Facts::of(m.lir);
    let kinds: Vec<RuleKind> = m.lir.rules.iter().map(|r| r.kind).collect();
    let outside = m.lir.handlers.iter().map(|h| h.ops.iter().map(|o| o.kind == OpKind::Task).collect()).collect();
    let mut marks = Marks { facts, kinds, outside, sites: Vec::new(), kept, names: 0 };
    for r in &mut m.lir.rules {
        if r.kind == RuleKind::Task {
            // A guard is asked as one thing. Defaults and the key are evaluated by the start, before there is a run.
            r.guards.iter_mut().for_each(|g| marks.look(&mut g.cond));
            if let Some(body) = r.body.expr_mut() {
                marks.expr(body);
            }
        }
    }
    Ok(marks.sites)
}

/// What nobody has a meaning for: an end without its result, a budget per something, some calls of a task by a task, and
/// a rule left behind that is not told all it asks for.
fn refused(lir: &Lir, task: &Rule) -> Vec<Diag> {
    let mut found = Vec::new();
    let stops = task.budget.within.is_some_and(|w| w.over == Over::Stop);
    if stops && task.result != LTy::Unit {
        let what = "`@within(.., over: stop)` of a task with a result, which a stopped run does not have";
        found.push(Diag::unsupported(task.info.span, what));
    }
    let left = task.task.iter().flat_map(|t| &t.retry).filter_map(|r| r.exhausted.as_ref());
    if let Some(x) = left.into_iter().find(|x| x.args.contains(&None)) {
        found.push(Diag::unsupported(x.span, "an `exhausted:` rule with a parameter that takes its default"));
    }
    if task.budget.within.is_some_and(|w| w.per.is_some()) {
        found.push(Diag::unsupported(
            task.info.span,
            "`@within(.., per: ..)` of a task: an attempt has no items to count",
        ));
    }
    for e in task.body.expr().into_iter().chain(task.guards.iter().map(|g| &g.cond)) {
        walk::exprs(e, &mut |x| {
            if let ExprKind::CallRule { rule, .. } = &x.kind {
                let called = lir.rule(*rule);
                let ends = called.budget.within.is_some_and(|w| w.over != Over::Report);
                if ends || called.replay.is_some() || called.task.as_ref().is_some_and(|t| !t.retry.is_empty()) {
                    let what = "a call, from a task, of a task that has a run of its own: start it";
                    found.extend((called.kind == RuleKind::Task).then(|| Diag::unsupported(x.span, what)));
                }
            }
        });
    }
    found
}

struct Marks {
    facts: Facts,
    kinds: Vec<RuleKind>,
    /// By handler and operation: whether it is a call to the outside.
    outside: Vec<Vec<bool>>,
    sites: Vec<LTy>,
    kept: String,
    names: u32,
}

impl Marks {
    fn is_step(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::CallRule { rule, .. } => self.kinds[rule.index()] == RuleKind::Rule,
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
            let task = matches!(&x.kind, ExprKind::CallRule { rule, .. } if self.kinds[rule.index()] == RuleKind::Task);
            found |= task || self.is_step(x) || matches!(x.kind, ExprKind::All { .. } | ExprKind::Race { .. });
        });
        found
    }

    /// Makes a look of it, when it can give another value in another pass.
    fn look(&mut self, e: &mut Expr) {
        if matches!(e.kind, ExprKind::Lambda(_)) || !self.facts.expr(e).needs_machine() {
            return;
        }
        let at = At { span: e.span, via: e.via };
        let site = self.site(&e.ty);
        let value = std::mem::replace(e, at.unit());
        let ty = value.ty.clone();
        *e = at.e(ExprKind::Look { site, value: Box::new(value) }, ty);
    }

    fn site(&mut self, gives: &LTy) -> u32 {
        self.sites.push(gives.clone());
        id32(self.sites.len() - 1)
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
        let step = at.e(ExprKind::Step { site, call: Box::new(call) }, ty.clone());
        *e = if before.is_empty() {
            step
        } else {
            before.push(at.ret(step));
            at.value(before, ty)
        };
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
