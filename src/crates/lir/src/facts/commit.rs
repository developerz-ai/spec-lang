//! What makes a rule all or nothing: whether something can end its call after its first write.
//!
//! The rule is followed in evaluation order. A branch that returns or fails does not reach what comes after it; a
//! loop's body is followed twice. A rule called inside puts back its own writes, so its ends count only against what
//! was written before the call.

use super::{Effects, Facts};
use crate::node::*;
use crate::program::{Body, Rule};
use crate::walk;
use spec_lang_ir::RuleKind;

/// What a call of a rule needs so that a call that ends without a value leaves no trace.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Commit {
    /// It writes no state and performs no operation: nothing to put back.
    ReadOnly,
    /// Nothing can end the call after its first write or operation.
    NoUndo,
    /// It can: the caller of the rule's body must be able to put back what it wrote.
    Undo,
}

pub(super) fn of(facts: &Facts, r: &Rule) -> Commit {
    let mut at = Follow { facts, written: false, ever: false, late: false, handled: false };
    for p in &r.params {
        p.default.iter().for_each(|d| at.expr(d));
        at.ends(&facts.check(&p.check));
    }
    for g in &r.guards {
        at.handling(|at| at.expr(&g.cond));
        g.error.args.iter().for_each(|a| at.expr(a));
        at.late |= at.written;
    }
    for c in &r.pre {
        at.handling(|at| at.expr(&c.cond));
        at.late |= at.written;
    }
    r.olds.iter().for_each(|(_, e)| at.expr(e));
    match &r.body {
        Body::Expr(e) => at.expr(e),
        // Nobody has looked into one.
        Body::Machine(_) => (at.ever, at.late) = (true, true),
        // Nothing of the program to put back: what a library did stays done.
        Body::Extern(_) | Body::Template => {}
    }
    // The body may have returned before or after a write.
    at.written = at.ever;
    r.result_check.iter().for_each(|d| at.ends(&facts.check(d)));
    // A contract that does not hold stops the call, and what is kept of one is a write.
    at.late |= at.written && !r.post.is_empty();
    if r.replay.is_some() || r.kind == RuleKind::Task {
        (at.ever, at.late) = (true, true);
    }
    match (at.ever, at.late) {
        (false, _) => Commit::ReadOnly,
        (true, false) => Commit::NoUndo,
        (true, true) => Commit::Undo,
    }
}

struct Follow<'f> {
    facts: &'f Facts,
    /// Something may have been written before this point.
    written: bool,
    /// Something is written somewhere.
    ever: bool,
    /// Something can end the call after a write.
    late: bool,
    /// Inside the value of an `else` or in a guard: a failure goes no further.
    handled: bool,
}

impl Follow<'_> {
    /// Something with these effects may end the call here.
    fn ends(&mut self, fx: &Effects) {
        self.late |= self.written && (fx.stops || fx.blocks || !self.handled && fx.can_fail());
    }

    fn writes(&mut self, fx: &Effects) {
        if is_write(fx) {
            self.written = true;
            self.ever = true;
        }
    }

    fn handling(&mut self, f: impl FnOnce(&mut Self)) {
        let outer = std::mem::replace(&mut self.handled, true);
        f(self);
        self.handled = outer;
    }

    /// Each alternative from here; after them, what any that goes on may have written.
    fn branches(&mut self, alternatives: &mut [&mut dyn FnMut(&mut Self) -> bool]) {
        let before = self.written;
        let mut after = false;
        for run in alternatives {
            self.written = before;
            let goes_on = run(self);
            after |= goes_on && self.written;
        }
        self.written = after;
    }

    fn expr(&mut self, e: &Expr) {
        let fx = self.facts.effects(e);
        if !is_write(&fx) {
            return self.ends(&fx);
        }
        match &e.kind {
            ExprKind::If { cond, then, els } => {
                self.expr(cond);
                self.branches(&mut [&mut |at| at.value(then), &mut |at| at.value(els)]);
            }
            ExprKind::Match { scrutinee, arms } => {
                self.expr(scrutinee);
                self.ends(&self.facts.own(e));
                let before = self.written;
                let mut after = false;
                for a in arms {
                    self.written = before;
                    self.ends(&self.facts.pat(&a.pat));
                    let goes_on = self.value(&a.value);
                    after |= goes_on && self.written;
                }
                self.written = after;
            }
            ExprKind::Else { value, fallback, .. } => {
                self.handling(|at| at.expr(value));
                self.expr(fallback);
            }
            ExprKind::TryCall(call) => self.handling(|at| at.expr(call)),
            ExprKind::Block(b) => {
                // A `return` in it goes on here, with what was written before it.
                let outer = std::mem::replace(&mut self.ever, false);
                self.stmts(&b.stmts);
                self.written |= self.ever;
                self.ever |= outer;
            }
            // Anything else does what it does after what is in it.
            _ => {
                walk::operands(e, &mut |x| self.expr(x));
                self.node(e);
            }
        }
    }

    /// What `e` itself does after the expressions in it.
    fn node(&mut self, e: &Expr) {
        let own = self.facts.own(e);
        self.ends(&own);
        // A rule and an operation end before they write or put it back; anything else that writes may write, then end.
        let whole = matches!(e.kind, ExprKind::CallRule { .. } | ExprKind::Effect { .. } | ExprKind::EffectRead { .. });
        self.writes(&own);
        if !whole && is_write(&own) {
            self.ends(&own);
        }
    }

    /// Whether evaluation goes on after `e`.
    fn value(&mut self, e: &Expr) -> bool {
        self.expr(e);
        e.ty != crate::LTy::Never
    }

    fn stmts(&mut self, list: &[Stmt]) {
        list.iter().for_each(|s| self.stmt(s));
    }

    fn block(&mut self, b: &Block) -> bool {
        self.stmts(&b.stmts);
        !walk::diverges(&b.stmts)
    }

    fn stmt(&mut self, s: &Stmt) {
        match &s.kind {
            StmtKind::Let { value, check, .. } => {
                self.expr(value);
                check.iter().for_each(|c| self.ends(&self.facts.check(c)));
            }
            StmtKind::Assign { place, value } => {
                self.expr(value);
                self.place(place, None);
            }
            StmtKind::Mutate { place, op, args } => {
                args.iter().for_each(|a| self.expr(a));
                self.place(place, Some((*op, args)));
            }
            StmtKind::Expr(e) => self.expr(e),
            StmtKind::Return(v) => v.iter().for_each(|e| self.expr(e)),
            StmtKind::If { cond, then, els } => {
                self.expr(cond);
                self.branches(&mut [&mut |at| at.block(then), &mut |at| els.as_ref().is_none_or(|b| at.block(b))]);
            }
            StmtKind::Match { scrutinee, arms } => {
                self.expr(scrutinee);
                let before = self.written;
                let mut after = false;
                for a in arms {
                    self.written = before;
                    self.ends(&self.facts.pat(&a.pat));
                    let goes_on = self.block(&a.body);
                    after |= goes_on && self.written;
                }
                self.written = after;
            }
            StmtKind::For { iter, body, .. } => {
                self.expr(iter);
                for _ in 0..2 {
                    self.branches(&mut [&mut |at| at.block(body), &mut |_| true]);
                }
            }
            StmtKind::While { cond, body } => {
                for _ in 0..2 {
                    self.expr(cond);
                    self.branches(&mut [&mut |at| at.block(body), &mut |_| true]);
                    // The evaluation budget ends a loop that does not.
                    self.late |= self.written;
                }
            }
            // Only a test has these.
            StmtKind::Assert(_) | StmtKind::Expect { .. } => {
                let fx = self.facts.statements(std::slice::from_ref(s));
                self.writes(&fx);
                self.ends(&fx);
            }
        }
    }

    /// Keys, then everything that can refuse the write, then the write.
    fn place(&mut self, p: &Place, change: Option<(crate::Prim, &[Expr])>) {
        walk::keys(p).for_each(|k| self.expr(k));
        let fx = self.facts.write(p, change);
        self.ends(&fx);
        self.writes(&fx);
    }
}

fn is_write(fx: &Effects) -> bool {
    !fx.writes.is_empty() || !fx.ops.is_empty()
}
