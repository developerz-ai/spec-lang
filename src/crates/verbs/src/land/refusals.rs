//! What the refusals of a program go by. A clause, a `fail` or an `assert` in a body that reads as it did refuses others where something that it
//! reads is another one: a `fn` that gives the limit, or what a rule writes into a state. Runs may not come to that.

use super::helpers::{Helpers, declared, is_check, reached};
use super::parts::{asserts, body_of, defaults};
use super::weaker::Finder;
use crate::diff::Which;
use spec_lang_ir::refs::{Phase, refs_of};
use spec_lang_ir::visit::{walk_expr, walk_stmt, walk_stmts_in_expr};
use spec_lang_ir::{Body, DeclRef, EventId, Expr, ExprKind, NameTarget, Program, RuleId, StateId, Stmt, StmtKind};
use spec_lang_syntax::Span;
use std::collections::BTreeSet;

pub(super) struct Refusals {
    /// What a clause, or a body that fails somewhere, asks by.
    read: BTreeSet<DeclRef>,
    /// The states among these.
    states: BTreeSet<StateId>,
    /// All of these, and what says what stands in the states: what they begin with, and the rules that write them, with
    /// what those lean on. `until = now() + LAPSE;` is why another `LAPSE` lets others in by `now() < until`.
    behind: BTreeSet<DeclRef>,
    /// The events by which one of these rules runs.
    events: BTreeSet<EventId>,
}

impl Helpers<'_> {
    pub(super) fn refusals(&self) -> Refusals {
        self.behind(self.p.own().flat_map(|d| self.refuses_by(d)).collect())
    }

    /// What another meaning of `d` may come from: of a check what says what it asks, of all else what it comes to; and of one
    /// that refuses by a state whatever says what stands there.
    pub(super) fn leans(&self, d: DeclRef) -> BTreeSet<DeclRef> {
        let mut all = self.comes_from(d);
        if !matches!(d, DeclRef::Law(_) | DeclRef::Test(_)) {
            all.extend(self.behind(self.refuses_by(d)).behind);
        }
        all
    }

    /// What refusals go by that `read` this.
    fn behind(&self, read: BTreeSet<DeclRef>) -> Refusals {
        let states: BTreeSet<StateId> = states_of(&read);
        let rules = || (0..).map(RuleId).zip(&self.effects);
        let mut writers: BTreeSet<RuleId> =
            rules().filter(|(_, e)| !e.writes.is_disjoint(&states)).map(|(r, _)| r).collect();
        // Whoever announces it causes what a listener writes.
        let mut events: BTreeSet<EventId> = BTreeSet::new();
        loop {
            let known = writers.len();
            let heard = |e: &EventId| self.p.event(*e).listeners.iter().any(|l| writers.contains(&l.rule));
            events.extend(rules().flat_map(|(_, e)| &e.emits).filter(|e| heard(e)));
            writers.extend(rules().filter(|(_, e)| !e.emits.is_disjoint(&events)).map(|(r, _)| r));
            if writers.len() == known {
                break;
            }
        }
        let open = writers.into_iter().map(DeclRef::Rule).chain(read.iter().copied()).collect();
        Refusals { behind: reached(self.p, open, &|r| !is_check(r)), read, states, events }
    }

    /// What `d` asks to refuse somebody, in its clauses and in a body that stops some, and what that leads to.
    pub(super) fn refuses_by(&self, d: DeclRef) -> BTreeSet<DeclRef> {
        let refs = refs_of(self.p, d).into_iter().filter(|r| matches!(r.phase, Phase::Access | Phase::Guard));
        let mut first: Vec<DeclRef> = refs.filter_map(|r| declared(&r)).collect();
        let asserts = !asserts(self.p, d).is_empty();
        first.extend(body_of(self.p, d).into_iter().flat_map(|body| asked_in(self.p, body, asserts)));
        reached(self.p, first, &|r| !is_check(r))
    }
}

pub(super) fn states_of(all: &BTreeSet<DeclRef>) -> BTreeSet<StateId> {
    all.iter().filter_map(|d| if let DeclRef::State(s) = d { Some(*s) } else { None }).collect()
}

/// What a body that fails somewhere, or `asserts` something, names, but where that is only written into a state or given
/// back.
fn asked_in(p: &Program, body: &Expr, asserts: bool) -> BTreeSet<DeclRef> {
    let is_fail = |e: &Expr| matches!(e.kind, ExprKind::Fail(_));
    let mut fails = asserts;
    walk_expr(p, body, &mut |e| fails |= is_fail(e));
    if !fails {
        return BTreeSet::new();
    }
    let mut idle: Vec<Span> = Vec::new();
    walk_stmts_in_expr(p, body, &mut |s| {
        let mut fails = false;
        walk_stmt(p, s, &mut |e| fails |= is_fail(e));
        if !fails && (matches!(s.kind, StmtKind::Return(_)) || written(s).is_some()) {
            idle.push(s.span);
        }
    });
    let is_idle = |at: Span| idle.iter().any(|s| s.lo <= at.lo && at.hi <= s.hi);
    let named = p.names_in(body.span).filter(|n| !is_idle(n.span));
    named.filter_map(|n| if let NameTarget::Decl(d) = n.to { Some(d) } else { None }).collect()
}

/// The state that a statement changes, and nothing else.
fn written(s: &Stmt) -> Option<StateId> {
    match &s.kind {
        StmtKind::Assign { place, .. } | StmtKind::Mutate { place, .. } => place.state(),
        _ => None,
    }
}

impl Finder<'_> {
    /// Whether something refuses by one that answers otherwise, though what it refuses reads as it did.
    pub(super) fn is_behind_a_refusal(&self, [a, b]: [DeclRef; 2], through: &[String]) -> bool {
        let [then, now] = &self.refusals;
        // A rule may have come to write what another one refuses by.
        (then.behind.contains(&a) || now.behind.contains(&b))
            && match (a, b) {
                (DeclRef::Type(_), DeclRef::Type(_)) => self.has_another_default([a, b]),
                // A type that is another one says so itself.
                (DeclRef::State(_), DeclRef::State(_)) if !through.is_empty() => {
                    let named = |name: &String| self.pairs.index(Which::New).by_name(name).map(|e| e.r);
                    !through.iter().all(|name| matches!(named(name), Some(DeclRef::Type(_))))
                }
                (DeclRef::Rule(x), DeclRef::Rule(y)) => {
                    then.read.contains(&a) || self.has_another_default([a, b]) || !self.writes_only_beside([x, y])
                }
                _ => true,
            }
    }

    /// Whether a field of a type, or a parameter, is something else when nobody gives it. One that is new says nothing of the
    /// others.
    pub(super) fn has_another_default(&self, refs: [DeclRef; 2]) -> bool {
        let now = defaults(self.pairs.program(Which::New), refs[1]);
        let is_another =
            |name: &str, was: &Expr| now.iter().any(|(of, now)| of == name && !self.is_same(was.span, now.span));
        defaults(self.pairs.program(Which::Old), refs[0]).iter().any(|(name, was)| is_another(name, was))
    }

    /// Whether one that refuses some goes by something else when nobody gives it.
    pub(super) fn asks_by_another_default(&self, refs: [DeclRef; 2]) -> bool {
        let clauses = self.pairs.index(Which::Old).clauses(self.pairs.program(Which::Old), refs[0]);
        let refuses = clauses.iter().any(|c| ["access", "guard", "pre"].contains(&c.note.as_str()));
        refuses && self.has_another_default(refs)
    }

    /// Whether a rule does all that it did, and is new only in what it gives back, writes into a state that nobody refuses
    /// by, or announces to who writes none of these.
    fn writes_only_beside(&self, [x, y]: [RuleId; 2]) -> bool {
        let [p, q] = [self.pairs.program(Which::Old), self.pairs.program(Which::New)];
        let (Some(old), Some(new)) = (steps(&p.rule(x).body), steps(&q.rule(y).body)) else { return false };
        let is_beside = |s: &Stmt| {
            let is_asked = |state: StateId| {
                let was = self.pairs.there(Which::New, DeclRef::State(state));
                self.refusals[1].states.contains(&state)
                    || matches!(was, Some(DeclRef::State(was)) if self.refusals[0].states.contains(&was))
            };
            let calls = |n: NameTarget| matches!(n, NameTarget::Decl(DeclRef::Rule(_)));
            let is_told = match &s.kind {
                StmtKind::Expr(e) => {
                    matches!(&e.kind, ExprKind::Emit { event, .. } if !self.refusals[1].events.contains(event))
                }
                _ => written(s).is_some_and(|state| !is_asked(state)),
            };
            is_told && !q.names_in(s.span).any(|n| calls(n.to))
        };
        let mut left = old.into_iter().peekable();
        for step in new {
            if left.next_if(|was| self.is_same(was.span, step.span)).is_none() && !is_beside(step) {
                return false;
            }
        }
        left.next().is_none()
    }
}

/// The statements of a body, but for what it gives back.
fn steps(body: &Body) -> Option<Vec<&Stmt>> {
    let ExprKind::Block(block) = &body.expr()?.kind else { return None };
    Some(block.stmts.iter().filter(|s| !matches!(s.kind, StmtKind::Return(_))).collect())
}
