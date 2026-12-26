//! What runs because something else did: a listener after the rule that emitted its event.

use super::{Backoff, HandlerOp, OpKind, Program, RuleKind, Timer};
use crate::expr::{BinOp, Callee, Effect, Expr, ExprKind};
use crate::ids::*;
use crate::native::EngineOp;
use crate::num::Suffix;
use crate::refs::{RefKind, Target, refs_of};
use crate::stands::Stand;
use crate::ty::{TraceSet, Ty};
use crate::visit::{exprs_of, walk_expr};
use std::collections::BTreeSet;

impl Program {
    /// The rules and tasks of a trace and those they cause, to the last: who listens to an event that one of them emits,
    /// a task that one of them starts, the rules and runs that are steps of a task, and the one it leaves behind when it
    /// fails for good. In the order of the ids. A rule that is only called inside another is no step of its own, and is not among
    /// them.
    pub fn caused_by(&self, set: &TraceSet) -> Vec<RuleId> {
        let mut caused: BTreeSet<RuleId> = set.rules.iter().copied().collect();
        let mut todo: Vec<RuleId> = set.rules.clone();
        while let Some(r) = todo.pop() {
            let events = self.emitted_by(r);
            let heard = events.iter().flat_map(|e| self.event(*e).listeners.iter().map(|l| l.rule));
            let of = self.rule(r);
            let steps = if of.kind == RuleKind::Task { self.steps_of(r) } else { BTreeSet::new() };
            let left = of.retry.iter().filter_map(|x| x.exhausted.as_ref()).map(|x| x.rule);
            let next = heard.chain(self.started_by(r)).chain(steps).chain(left);
            todo.extend(next.filter(|r| caused.insert(*r)));
        }
        caused.into_iter().collect()
    }

    /// What the task `r` calls, itself or in a task whose steps are its own: each rule is a commit, each task a run.
    fn steps_of(&self, r: RuleId) -> BTreeSet<RuleId> {
        let mut out = BTreeSet::new();
        let (mut seen, mut todo) = (BTreeSet::from([r]), vec![r]);
        while let Some(r) = todo.pop() {
            for x in self.called_in(r) {
                let called = self.rule(x);
                if called.kind == RuleKind::Rule || called.has_own_run() {
                    out.insert(x);
                } else if seen.insert(x) {
                    todo.push(x);
                }
            }
        }
        out
    }

    /// The tasks that a commit of the rule `r` may start, or the task `r` itself.
    fn started_by(&self, r: RuleId) -> BTreeSet<RuleId> {
        let mut out = BTreeSet::new();
        let (mut seen, mut todo) = (BTreeSet::from([r]), vec![r]);
        while let Some(r) = todo.pop() {
            for e in exprs_of(self, DeclRef::Rule(r)) {
                walk_expr(self, e, &mut |x| {
                    if let ExprKind::Start { task, .. } = &x.kind {
                        out.insert(*task);
                    }
                });
            }
            todo.extend(self.called_in(r).into_iter().filter(|x| seen.insert(*x)));
        }
        out
    }

    /// The rules and tasks that `r` calls by name.
    fn called_in(&self, r: RuleId) -> BTreeSet<RuleId> {
        let mut out = BTreeSet::new();
        for e in exprs_of(self, DeclRef::Rule(r)) {
            walk_expr(self, e, &mut |x| {
                if let ExprKind::Call { callee: Callee::Rule(r), .. } = &x.kind {
                    out.insert(*r);
                }
            });
        }
        out
    }

    /// The events a commit of `r` may emit: its own, and those of the rules it calls.
    pub fn emitted_by(&self, r: RuleId) -> BTreeSet<EventId> {
        let mut out = BTreeSet::new();
        let (mut seen, mut todo) = (BTreeSet::from([r]), vec![r]);
        while let Some(r) = todo.pop() {
            for e in exprs_of(self, DeclRef::Rule(r)) {
                walk_expr(self, e, &mut |x| match &x.kind {
                    ExprKind::Emit { event, .. } => {
                        out.insert(*event);
                    }
                    ExprKind::Call { callee: Callee::Rule(r), .. } if seen.insert(*r) => todo.push(*r),
                    _ => {}
                });
            }
        }
        out
    }

    /// The triggers that fall due by themselves, each with its rule and its place among the triggers of it, in the order
    /// of the source.
    pub fn timers(&self) -> Vec<(RuleId, u32, &Timer)> {
        let of = |r: RuleId| (0..).zip(&self.rule(r).triggers).filter_map(move |(i, t)| Some((r, i, t.timer()?)));
        let rules = self.own().filter_map(|d| if let DeclRef::Rule(r) = d { Some(r) } else { None });
        let mut all: Vec<_> = rules.flat_map(of).collect();
        all.sort_by_key(|(r, i, _)| (self.rule(*r).info.module, self.rule(*r).info.span.lo, *i));
        all
    }

    /// Whether time passes in a trace of `set`: a timer calls a rule of it, a task runs in it, or something that runs in
    /// it reads the clock or writes a state in which a record takes an edge by itself.
    pub fn is_timed(&self, set: &TraceSet) -> bool {
        let by_timer = self.timers().iter().any(|(r, ..)| set.rules.contains(r));
        by_timer || {
            let caused = self.caused_by(set);
            caused.iter().any(|r| self.rule(*r).kind == RuleKind::Task)
                || self.asks(caused.clone(), is_clock)
                || self.writes_what_leaves(caused)
        }
    }

    /// Whether a call of `r` that changes nothing changes nothing at any other time either, in the same states: neither
    /// it nor anything it reaches asks a handler, the clock and chance among them.
    pub fn is_the_same_at_any_time(&self, r: RuleId) -> bool {
        !self.asks(vec![r], |_| true)
    }

    /// Whether the time is all that a call of `r` asks for: neither it nor anything it reaches asks another handler, or
    /// keeps what it gave for the next call.
    pub fn asks_only_the_time(&self, r: RuleId) -> bool {
        let keeps = |d| match d {
            DeclRef::Rule(r) => self.rule(r).idempotent.is_some(),
            DeclRef::Fn(f) => self.func(f).memo.is_some(),
            _ => false,
        };
        !self.asks(vec![r], |op| !is_clock(op)) && !self.reach(vec![r], keeps)
    }

    /// Whether the value of `e` moves with the clock, as `now()`, `now() - since` and `end - now()` do: by as much as time
    /// passes, forward (`true`) or back. `None` where the text does not say so.
    pub fn moves_with_the_clock(&self, e: &Expr) -> Option<bool> {
        match &e.kind {
            ExprKind::EffectRead(x) => is_clock(self.effect_op(*x)).then_some(true),
            // `now` of core, whose body is `clock.now`. A claim about what it gives could look at the time as well.
            ExprKind::Call { callee: Callee::Fn(f), .. } => {
                let f = self.func(*f);
                let is_plain = f.params.is_empty() && f.pre.is_empty() && f.post.is_empty() && f.access.is_empty();
                match f.body.expr().filter(|_| is_plain && f.result == Some(Ty::Time))?.kind {
                    ExprKind::EffectRead(x) => is_clock(self.effect_op(x)).then_some(true),
                    _ => None,
                }
            }
            ExprKind::Binary(op @ (BinOp::Add | BinOp::Sub), l, r) => {
                match (self.moves_with_the_clock(l), self.moves_with_the_clock(r)) {
                    (Some(forward), None) => Some(forward),
                    (None, Some(forward)) => Some(forward == (*op == BinOp::Add)),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// Whether `r`, or anything it reaches, reads the time.
    pub fn reads_clock(&self, r: RuleId) -> bool {
        self.asks(vec![r], is_clock)
    }

    /// Whether `r`, or anything it reaches, asks for a number or an identity of its own: `random.int(..)`, `Id.fresh()`.
    pub fn is_drawn(&self, r: RuleId) -> bool {
        self.asks(vec![r], is_draw)
    }

    /// Whether `r`, or anything it reaches, waits for a reply from outside.
    pub fn calls_out(&self, r: RuleId) -> bool {
        self.asks(vec![r], |op| op.is_some_and(|op| op.kind == OpKind::Task && op.native.is_none()))
    }

    /// Whether one of `rules`, or anything they reach, does an operation of a handler that `is` one of those.
    fn asks(&self, rules: Vec<RuleId>, is: impl Fn(Option<&HandlerOp>) -> bool) -> bool {
        self.reach(rules, |d| performs(self, d).into_iter().any(|e| is(self.effect_op(e))))
    }

    /// The states in which a record takes an edge by itself, once its time has come: no rule writes that.
    pub fn moved_by_time(&self) -> BTreeSet<StateId> {
        let leaves = |s: &Stand| self.flow(s.flow).edges.iter().any(|e| e.after.is_some());
        self.stands().iter().filter(|s| leaves(s)).map(|s| s.state).collect()
    }

    /// Whether one of `rules`, or anything they reach, writes a state in which a record takes an edge by itself.
    fn writes_what_leaves(&self, rules: Vec<RuleId>) -> bool {
        let states = self.moved_by_time();
        let is_one = |to: Target| matches!(to, Target::Decl(DeclRef::State(s)) if states.contains(&s));
        !states.is_empty()
            && self.reach(rules, |d| refs_of(self, d).iter().any(|r| r.kind == RefKind::Writes && is_one(r.to)))
    }

    /// Whether `found` says so of one of `rules` or of anything they reach. What two of them reach is looked at once.
    fn reach(&self, rules: Vec<RuleId>, found: impl Fn(DeclRef) -> bool) -> bool {
        let mut todo: Vec<DeclRef> = rules.into_iter().map(DeclRef::Rule).collect();
        let mut seen: BTreeSet<DeclRef> = todo.iter().copied().collect();
        while let Some(d) = todo.pop() {
            if found(d) {
                return true;
            }
            let named = refs_of(self, d).into_iter();
            let named = named.filter_map(|r| if let Target::Decl(to) = r.to { Some(to) } else { None });
            todo.extend(named.filter(|to| seen.insert(*to)));
        }
        false
    }

    /// The lengths of time that the program names outside its tests, in nanoseconds.
    pub fn lengths(&self) -> BTreeSet<i128> {
        let mut out = BTreeSet::new();
        for d in self.own().filter(|d| !matches!(d, DeclRef::Test(_))) {
            if let DeclRef::Flow(f) = d {
                out.extend(self.flow(f).edges.iter().filter_map(|e| e.after));
            }
            for e in exprs_of(self, d) {
                walk_expr(self, e, &mut |x| {
                    if let ExprKind::Num(n) = &x.kind
                        && matches!(n.suffix, Suffix::Time(_))
                    {
                        out.extend(n.whole());
                    }
                });
            }
            if let DeclRef::Rule(r) = d {
                let r = self.rule(r);
                out.extend(r.budget.within.iter().map(|w| w.limit));
                out.extend(
                    r.retry.iter().filter_map(|x| if let Backoff::Fixed(d) = x.backoff { Some(d) } else { None }),
                );
            }
        }
        out
    }

    /// Whether the program asks for a number or an identity of its own: `random.int(..)`, `Id.fresh()`.
    pub fn draws(&self) -> bool {
        let mut found = false;
        for e in self.own().flat_map(|d| exprs_of(self, d)) {
            walk_expr(self, e, &mut |x| match &x.kind {
                ExprKind::Call { callee: Callee::Effect(e), .. } | ExprKind::EffectRead(e) => {
                    found |= is_draw(self.effect_op(*e));
                }
                _ => {}
            });
        }
        found
    }

    /// The events that some rule of the program emits.
    pub fn emitted(&self) -> BTreeSet<EventId> {
        self.own().flat_map(|d| if let DeclRef::Rule(r) = d { self.emitted_by(r) } else { BTreeSet::new() }).collect()
    }
}

fn is_draw(op: Option<&HandlerOp>) -> bool {
    op.is_some_and(|op| matches!(op.native, Some(EngineOp::RandomInt | EngineOp::RandomToken | EngineOp::IdFresh)))
}

fn is_clock(op: Option<&HandlerOp>) -> bool {
    op.is_some_and(|op| op.native == Some(EngineOp::ClockNow))
}

/// The operations of handlers that `d` does itself, as they stand in it.
pub(crate) fn performs(p: &Program, d: DeclRef) -> Vec<Effect> {
    let mut found = Vec::new();
    for e in exprs_of(p, d) {
        walk_expr(p, e, &mut |x| {
            if let ExprKind::EffectRead(e) | ExprKind::Call { callee: Callee::Effect(e), .. } = &x.kind {
                found.push(*e);
            }
        });
    }
    found
}
