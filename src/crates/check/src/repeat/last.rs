//! Whether a step is the last thing that a task does. Then nothing behind it fails, and no try comes after it.

use crate::fails::Fails;
use spec_lang_ir::visit::walk_stmt;
use spec_lang_ir::{Block, Callee, Expr, ExprKind, Program, RuleDecl, RuleKind, Stmt, StmtKind};
use spec_lang_syntax::Span;

/// What is behind the step.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Behind {
    /// Nothing that may fail, and the body goes on.
    Nothing,
    /// The body ends there.
    End,
    /// Another step, or something else that may fail.
    More,
}

pub(super) struct Last<'a, 'p> {
    pub(super) p: &'p Program,
    pub(super) fails: &'a Fails<'p>,
}

impl<'p> Last<'_, 'p> {
    /// Of the step at `at`, which `task` does. One of a task that it calls is taken for not the last.
    pub(super) fn is(&self, task: &'p RuleDecl, at: Span) -> bool {
        // Its time may be over behind any step.
        task.budget.within.is_none() && task.body.expr().is_some_and(|x| self.is_in(x, at))
    }

    /// Of the step at `at` in `b`, whatever is behind that.
    pub(super) fn is_of(&self, b: &'p Block, at: Span) -> bool {
        self.block(b, at) != Behind::More
    }

    pub(super) fn is_in(&self, x: &'p Expr, at: Span) -> bool {
        self.expr(x, at) != Behind::More
    }

    fn expr(&self, x: &'p Expr, at: Span) -> Behind {
        match &x.kind {
            _ if x.span == at => Behind::Nothing,
            ExprKind::Block(b) => self.block(b, at),
            ExprKind::If { then, els, .. } if then.span.meets(at) => self.expr(then, at),
            ExprKind::If { els, .. } if els.span.meets(at) => self.expr(els, at),
            ExprKind::Match { arms, .. } => {
                let arm = arms.iter().find(|a| a.value.span.meets(at));
                arm.map_or(Behind::More, |a| self.expr(&a.value, at))
            }
            _ => Behind::More,
        }
    }

    fn block(&self, b: &'p Block, at: Span) -> Behind {
        let Some(i) = b.stmts.iter().position(|s| s.span.meets(at)) else { return Behind::More };
        let found = self.stmt(&b.stmts[i], at);
        if found != Behind::Nothing {
            return found;
        }
        for s in &b.stmts[i + 1..] {
            match &s.kind {
                _ if self.may_fail(s) => return Behind::More,
                StmtKind::Return(_) => return Behind::End,
                _ => {}
            }
        }
        Behind::Nothing
    }

    fn stmt(&self, s: &'p Stmt, at: Span) -> Behind {
        match &s.kind {
            // Also a loop that does it once more.
            _ if !self.may_fail(s) => Behind::Nothing,
            StmtKind::Expr(x) | StmtKind::Let { value: x, .. } => self.expr(x, at),
            StmtKind::Return(Some(x)) if self.expr(x, at) != Behind::More => Behind::End,
            StmtKind::If { then, .. } if then.span.meets(at) => self.block(then, at),
            StmtKind::If { els: Some(els), .. } if els.span.meets(at) => self.block(els, at),
            StmtKind::Match { arms, .. } => {
                let arm = arms.iter().find(|a| a.body.span.meets(at));
                arm.map_or(Behind::More, |a| self.block(&a.body, at))
            }
            _ => Behind::More,
        }
    }

    fn may_fail(&self, s: &'p Stmt) -> bool {
        let mut found = false;
        walk_stmt(self.p, s, &mut |x| {
            found |= match &x.kind {
                ExprKind::Call { callee: Callee::Rule(r), .. } if self.p.rule(*r).kind == RuleKind::Task => true,
                ExprKind::Fail(_) => true,
                // A listener that refuses fails nobody else, and a stop, as by a claim, begins no other try.
                _ => self.fails.may(x),
            }
        });
        found
    }
}
