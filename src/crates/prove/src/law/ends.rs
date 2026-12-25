//! Whether every call of some rules ends in a step. A run that is stopped, by a broken promise, a `?hole` or a loop
//! without end, makes none, so nothing that is shown of steps is shown of it; `test` is red there, or blocked.

use crate::draw::Decl;
use crate::run::{self, Level, Options, Report};
use crate::unasked::{self, Unasked};
use spec_lang_ir::{Program, RuleId};
use spec_lang_lir::facts::{Callee, Facts};
use spec_lang_lir::node::StmtKind;
use spec_lang_lir::{Body, Lir, walk};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Ends<'a> {
    prog: &'a Program,
    lir: &'a Lir,
    facts: &'a Facts,
    options: Options,
    /// What callers owe that nobody rules on.
    unasked: Vec<Unasked>,
    /// Of each declaration that was looked at the first promise that is not proven.
    open: BTreeMap<Decl, Option<String>>,
}

impl<'a> Ends<'a> {
    /// `known`: the declarations that were ruled on before. The others are when they are needed.
    pub fn new(prog: &'a Program, lir: &'a Lir, facts: &'a Facts, known: &[Report], options: Options) -> Self {
        let open = known.iter().map(|r| (r.decl, promise_open(r))).collect();
        Ends { prog, lir, facts, options, unasked: unasked::all(prog, lir, facts), open }
    }

    /// Why a call of one of these may end in no step; `None` when each ends in one.
    pub fn not_shown(&mut self, rules: &BTreeSet<RuleId>) -> Option<String> {
        for &r in rules {
            if self.facts.callee(Callee::Rule(r)).blocks {
                return Some(format!("`{}` can come to a `?hole` or a `foreign` body", self.name(Decl::Rule(r))));
            }
        }
        for owes in &self.unasked {
            if rules.iter().any(|r| unasked::comes_to(self.facts, *r, owes.by)) {
                return Some(format!("nobody rules on what `{}` is owed: {}", self.name(owes.of), owes.piece.what));
            }
        }
        let calls = rules.iter().filter(|r| self.facts.callee(Callee::Rule(**r)).stops);
        let calls =
            calls.flat_map(|&r| self.facts.callee(Callee::Rule(r)).calls.iter().copied().chain([Callee::Rule(r)]));
        let mut decls = BTreeSet::new();
        for c in calls {
            decls.insert(match c {
                // What is ruled of a `fn` is ruled of its copies too.
                Callee::Fn(f) => Decl::Fn(f).origin(self.lir),
                Callee::Rule(r) => Decl::Rule(r),
                // A constant is there before any call, and a claim that is stopped is one that does not hold.
                Callee::Const(_) | Callee::Claim(_) => continue,
            });
        }
        if let Some(d) = decls.iter().find(|d| self.may_go_on(**d)) {
            return Some(format!("nothing shows that `{}` ends", self.name(*d)));
        }
        // What such a rule does the first time is looked at in the rule itself.
        decls.retain(|d| !matches!(d, Decl::Rule(r) if self.lir.rule(*r).first_of.is_some()));
        let new: Vec<Decl> = decls.iter().filter(|d| !self.open.contains_key(d)).copied().collect();
        if !new.is_empty() {
            match run::prove(self.prog, self.lir, &new, self.options) {
                Ok(reports) => self.open.extend(reports.iter().map(|r| (r.decl, promise_open(r)))),
                Err(d) => return Some(d.message.to_string()),
            }
        }
        decls.iter().find_map(|d| self.open.get(d).cloned().flatten())
    }

    fn name(&self, d: Decl) -> &'a str {
        &d.info(self.lir).qualified
    }

    /// It calls itself, or it has a loop that its condition ends.
    fn may_go_on(&self, d: Decl) -> bool {
        let callee = match d {
            Decl::Fn(f) => Callee::Fn(f),
            Decl::Rule(r) => Callee::Rule(r),
        };
        let mut loops = false;
        if let Body::Expr(e) = d.body(self.lir) {
            walk::stmts(e, &mut |s| loops = loops || matches!(s.kind, StmtKind::While { .. }));
        }
        loops || self.facts.is_recursive(callee)
    }
}

/// What may stop a run of the declaration: a promise that is not proven, or a piece that nobody looked into.
fn promise_open(r: &Report) -> Option<String> {
    if !(r.audit.wrong.is_empty() && r.unsound.is_empty() && r.refused.is_empty()) {
        return Some(format!("the terms of `{}` are not what it does", r.name));
    }
    if let Some(piece) = r.not_seen.first() {
        return Some(format!("a piece of `{}` is not looked into: {}", r.name, piece.what));
    }
    let open = r.claims.iter().find(|c| c.kind.stops_a_call() && !matches!(c.level, Level::Proven { .. }));
    open.map(|c| format!("`{}` is not proven", c.key))
}
