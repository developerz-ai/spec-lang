//! What runs because something else did: a listener after the rule that emitted its event.

use super::{Program, Timer};
use crate::expr::{Callee, Effect, ExprKind};
use crate::ids::*;
use crate::native::EngineOp;
use crate::num::Suffix;
use crate::refs::{Target, refs_of};
use crate::ty::TraceSet;
use crate::visit::{exprs_of, walk_expr};
use std::collections::BTreeSet;

impl Program {
    /// The rules of a trace and those they cause, to the last: who listens to an event that one of them emits. In the
    /// order of the ids. A rule that is only called inside another is no step of its own, and is not among them.
    pub fn caused_by(&self, set: &TraceSet) -> Vec<RuleId> {
        let mut caused: BTreeSet<RuleId> = set.rules.iter().copied().collect();
        let mut todo: Vec<RuleId> = set.rules.clone();
        while let Some(r) = todo.pop() {
            let events = self.emitted_by(r);
            let heard = events.iter().flat_map(|e| self.event(*e).listeners.iter().map(|l| l.rule));
            todo.extend(heard.filter(|r| caused.insert(*r)));
        }
        caused.into_iter().collect()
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

    /// Whether time passes in a trace of `set`: a timer calls a rule of it, or something that runs in it reads the clock.
    pub fn is_timed(&self, set: &TraceSet) -> bool {
        let by_timer = self.timers().iter().any(|(r, ..)| set.rules.contains(r));
        by_timer || self.caused_by(set).into_iter().any(|r| self.reads_clock(r))
    }

    /// Whether `r`, or anything it reaches, reads the time.
    fn reads_clock(&self, r: RuleId) -> bool {
        let (mut seen, mut todo) = (BTreeSet::from([DeclRef::Rule(r)]), vec![DeclRef::Rule(r)]);
        while let Some(d) = todo.pop() {
            let mut found = false;
            for e in exprs_of(self, d) {
                walk_expr(self, e, &mut |x| {
                    if let ExprKind::EffectRead(e) = &x.kind {
                        found |= self.effect_op(*e).and_then(|o| o.native) == Some(EngineOp::ClockNow);
                    }
                });
            }
            if found {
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
            for e in exprs_of(self, d) {
                walk_expr(self, e, &mut |x| {
                    if let ExprKind::Num(n) = &x.kind
                        && matches!(n.suffix, Suffix::Time(_))
                    {
                        out.extend(n.whole());
                    }
                });
            }
        }
        out
    }

    /// Whether the program asks for a number or an identity of its own: `random.int(..)`, `Id.fresh()`.
    pub fn draws(&self) -> bool {
        let is_draw = |e: Effect| {
            let op = self.effect_op(e).and_then(|o| o.native);
            matches!(op, Some(EngineOp::RandomInt | EngineOp::RandomToken | EngineOp::IdFresh))
        };
        let mut found = false;
        for e in self.own().flat_map(|d| exprs_of(self, d)) {
            walk_expr(self, e, &mut |x| match &x.kind {
                ExprKind::Call { callee: Callee::Effect(e), .. } | ExprKind::EffectRead(e) => found |= is_draw(*e),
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
