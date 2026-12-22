//! What runs because something else did: a listener after the rule that emitted its event.

use super::Program;
use crate::expr::{Callee, ExprKind};
use crate::ids::*;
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

    /// The events that some rule of the program emits.
    pub fn emitted(&self) -> BTreeSet<EventId> {
        self.own().flat_map(|d| if let DeclRef::Rule(r) = d { self.emitted_by(r) } else { BTreeSet::new() }).collect()
    }
}
