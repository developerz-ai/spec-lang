//! What a pass over a run of a task evaluates by itself, as text. A run finishes on the body it began with
//! (`docs/idea/22-lifecycle.md`), and a pass begins at the top and takes what the journal has: two versions of a task
//! lead a run the same way when this text is the same.

use super::text::Printer;
use crate::Lir;
use crate::facts::Callee;
use crate::node::{Expr, ExprKind, Place, StmtKind};
use crate::program::{Contract, Field, Guard, Param, TaskRuns, TypeDef};
use crate::ty::{ClaimId, DTy, LTy};
use crate::walk;
use spec_lang_ir::{RuleKind, TypeId};
use spec_lang_world::{Digest, Record};
use std::collections::BTreeSet;

/// The task with every `fn`, constant, claim and type that its guards and its body reach, and the tasks that are a part
/// of it. A rule that a step calls is there by its name alone: what it gave is in the journal. No number in the text
/// hangs on what else the program has. What follows a failed attempt, `@retry`, is the rule `failed` of its runs; that it
/// keeps the indices of the queue and of the runs is not said, for no store has them.
pub fn pass(lir: &Lir, runs: &TaskRuns) -> String {
    let mut reach = Reach { lir, callees: BTreeSet::new(), types: BTreeSet::new(), next: Vec::new() };
    reach.callee(Callee::Rule(runs.task));
    reach.callee(Callee::Rule(runs.failed));
    while let Some(c) = reach.next.pop() {
        reach.inside(c);
    }
    let came = lir.kernel.iter().filter_map(|k| k.index.as_ref()?.came);
    let mut p = Printer::alone(lir, runs.indexed.into_iter().chain(runs.dropped).chain(came).collect());
    let mut all: Vec<String> = reach.callees.iter().map(|c| p.declaration(*c)).collect();
    all.extend(reach.types.iter().map(|t| lir.ty(*t)).filter(|t| !t.builtin).map(|t| p.type_decl(t)));
    all.sort_unstable();
    all.join("\n")
}

/// The hash of [`pass`], as a store keeps it of a run that lives: 16 hexadecimal digits.
pub fn pass_hash(lir: &Lir, runs: &TaskRuns) -> String {
    let mut text = Record::default();
    text.line(&pass(lir, runs));
    Digest::from(&text).to_string()
}

/// What is reached so far, and those of it that nobody has looked into.
struct Reach<'l> {
    lir: &'l Lir,
    callees: BTreeSet<Callee>,
    types: BTreeSet<TypeId>,
    next: Vec<Callee>,
}

impl<'l> Reach<'l> {
    fn callee(&mut self, c: Callee) {
        if self.callees.insert(c) {
            self.next.push(c);
        }
    }

    fn inside(&mut self, c: Callee) {
        let lir = self.lir;
        match c {
            Callee::Const(id) => self.expr(&lir.constant(id).value),
            Callee::Claim(id) => self.expr(&lir.claim(id).body),
            Callee::Fn(id) => {
                let f = lir.func(id);
                self.callable(&f.params, &f.guards, [&f.pre, &f.post], &f.olds);
                f.result_check.iter().for_each(|d| self.declared(d));
                f.body.expr().into_iter().for_each(|e| self.expr(e));
            }
            Callee::Rule(id) => {
                let r = lir.rule(id);
                self.callable(&r.params, &r.guards, [&r.pre, &r.post], &r.olds);
                r.result_check.iter().for_each(|d| self.declared(d));
                r.body.expr().into_iter().for_each(|e| self.expr(e));
            }
        }
    }

    fn callable(
        &mut self,
        params: &'l [Param],
        guards: &'l [Guard],
        contracts: [&'l Vec<Contract>; 2],
        olds: &'l [(String, Expr)],
    ) {
        for p in params {
            self.declared(&p.check);
            self.ty(&p.ty);
            p.default.iter().for_each(|e| self.expr(e));
        }
        guards.iter().flat_map(|g| std::iter::once(&g.cond).chain(&g.error.args)).for_each(|e| self.expr(e));
        contracts.into_iter().flatten().for_each(|c| self.expr(&c.cond));
        olds.iter().for_each(|(_, e)| self.expr(e));
    }

    fn expr(&mut self, e: &'l Expr) {
        walk::exprs(e, &mut |x| {
            self.ty(&x.ty);
            match &x.kind {
                ExprKind::CallFn { func, .. } => self.callee(Callee::Fn(*func)),
                ExprKind::Const(c) => self.callee(Callee::Const(*c)),
                ExprKind::CallRule { rule, .. } if self.lir.rule(*rule).kind == RuleKind::Task => {
                    self.callee(Callee::Rule(*rule));
                }
                ExprKind::FromData { to, .. } => self.declared(to),
                // Every other holds expressions, and those are walked.
                _ => {}
            }
        });
        walk::stmts(e, &mut |s| match &s.kind {
            StmtKind::Let { check, .. } => check.iter().for_each(|d| self.declared(d)),
            StmtKind::Assign { place, .. } | StmtKind::Mutate { place, .. } => self.place(place),
            StmtKind::Expr(_)
            | StmtKind::Return(_)
            | StmtKind::Assert(_)
            | StmtKind::For { .. }
            | StmtKind::While { .. }
            | StmtKind::If { .. }
            | StmtKind::Match { .. }
            | StmtKind::Expect { .. } => {}
        });
    }

    fn place(&mut self, p: &'l Place) {
        p.check.iter().chain(&p.key).for_each(|d| self.declared(d));
        p.around.iter().for_each(|(_, c)| self.claim(*c));
    }

    fn claim(&mut self, c: ClaimId) {
        self.callee(Callee::Claim(c));
    }

    fn declared(&mut self, d: &DTy) {
        match d {
            DTy::Where(_, c) => self.claim(*c),
            DTy::Named(t) => self.named(*t),
            DTy::Unchecked(t) => self.ty(t),
            _ => {}
        }
        d.inside().into_iter().for_each(|d| self.declared(d));
    }

    fn ty(&mut self, t: &LTy) {
        if let LTy::Named(id) = t {
            self.named(*id);
        }
        t.inside().into_iter().for_each(|t| self.ty(t));
    }

    fn named(&mut self, id: TypeId) {
        let lir = self.lir;
        // It has a variant for each step of every task, and a store keeps no run in the middle of an attempt.
        let is_entry = lir.kernel.as_ref().is_some_and(|k| k.entry == id);
        if is_entry || !self.types.insert(id) {
            return;
        }
        let mut fields = |fields: &'l [Field]| {
            for f in fields {
                self.declared(&f.check);
                self.ty(&f.ty);
                f.default.iter().for_each(|e| self.expr(e));
            }
        };
        match &lir.ty(id).def {
            TypeDef::Alias { of } => self.declared(of),
            TypeDef::Record { fields: of } => fields(of),
            TypeDef::Sum { variants } => variants.iter().for_each(|v| fields(&v.fields)),
            TypeDef::RuleSet { .. } | TypeDef::Template => {}
        }
    }
}
