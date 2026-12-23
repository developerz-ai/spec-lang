//! `rule`.

use crate::error::IrError;
use crate::expr::{Args, ErrorRef, Failure};
use crate::ids::*;
use crate::lower::Lowerer;
use crate::lower::cx::{BodyKind, Cx, OfRun, R};
use crate::lower::note::clauses;
use crate::program::*;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, ExprKind as AK, Tail};

impl Lowerer {
    pub(super) fn declare_rule(&mut self, info: DeclInfo) -> DeclRef {
        self.prog.rules.push(RuleDecl::new(info, RuleKind::Rule));
        DeclRef::Rule(RuleId(next_id(self.prog.rules.len() - 1)))
    }

    pub(super) fn rule_signature(&mut self, r: RuleId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        let params = self.lower_params(m, decl)?;
        let (result, result_own) = self.lower_owned_result(m, decl)?;
        let x = &mut self.prog.rules[r.index()];
        x.generics.clone_from(&self.generics);
        x.params = params;
        x.result = result;
        x.result_own = result_own;
        Ok(())
    }

    pub(super) fn rule_body(&mut self, r: RuleId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        let kind = self.prog.rule(r).kind;
        let body = if kind == RuleKind::Task { BodyKind::Task } else { BodyKind::Rule };
        let mut cx = self.params_cx(m, body, &decl.params, &self.prog.rule(r).params);
        let mut access = Vec::new();
        for clause in clauses(&decl.notes, "access") {
            let at = format!("access[{}]", access.len());
            // Who may call is asked by itself: what a clause binds is gone behind it.
            let mark = cx.mark();
            access.push(self.access_clause(&mut cx, clause).map_err(|e| e.with_at(at))?);
            cx.pop_to(mark);
        }
        let of_run = |what| if kind == RuleKind::Task { what } else { OfRun::Nothing };
        cx.of_run = of_run(OfRun::Due);
        let idempotent = self.idempotent_of(&mut cx, decl)?;
        cx.of_run = OfRun::Nothing;
        let (pre, post) = (self.pre_of(&mut cx, &decl.notes)?, self.post_of(&mut cx, &decl.notes)?);
        let mut guards = Vec::new();
        for clause in clauses(&decl.notes, "guard") {
            let at = format!("guard[{}]", guards.len());
            // What it binds is in scope of the clauses behind it, and of the body.
            guards.push(self.guard_clause(&mut cx, clause).map_err(|e| e.with_at(at))?);
        }
        let (uses, entries) = self.uses_of(m, &mut cx, &decl.notes)?;
        let fails = self.errors_of(m, &decl.notes)?;
        let triggers = self.triggers_of(m, decl)?;
        let retry = self.retries_of(r, m, decl)?;
        let budget = self.budget_of(m, decl)?;
        for t in &triggers {
            if let Trigger::Event { event, span } = t {
                self.listen(r, *event, *span)?;
            }
        }
        let body = match &decl.tail {
            Tail::Body(ast::Body::Foreign { lang, symbol }) => self.foreign_body(m, lang, symbol)?,
            _ => {
                cx.of_run = of_run(OfRun::All);
                self.written_body(&mut cx, decl)?
            }
        };
        let x = &mut self.prog.rules[r.index()];
        x.access = access;
        x.idempotent = idempotent;
        x.pre = pre;
        x.guards = guards;
        x.uses = uses;
        x.entries = entries;
        x.fails = fails;
        x.triggers = triggers;
        x.retry = retry;
        x.budget = budget;
        x.body = body;
        x.post = post;
        Ok(())
    }

    /// `condition else Error` or `condition else Error(data)` of a `@guard`. The data is asked for where the condition does
    /// not hold, so it knows no name that the condition binds.
    fn guard_clause(&mut self, cx: &mut Cx, clause: &ast::Expr) -> R<Guard> {
        let AK::Else(cond, err) = &clause.kind else {
            return Err(IrError::error("E-GUARD-FORM", clause.span, "a guard clause is `condition else Error`")
                .with_edit(clause.span, format!("{} else Refused", self.prog.snippet(clause.span))));
        };
        let name = if let AK::Call(name, _) = &err.kind { name } else { err };
        if name.as_name().is_none() {
            let what = "the error of a clause is a name, or a name with its data: `Full(cap)`";
            return Err(IrError::error("E-GUARD-FORM", err.span, what));
        }
        let error = self.lower_failure(cx, err)?;
        let cond = self.lower_condition(cx, cond)?;
        Ok(Guard { cond, error, span: clause.span })
    }

    /// The error behind the `else` of an `@access` clause, which tells nobody more than its name.
    pub(crate) fn clause_error(&mut self, cx: &mut Cx, err: &ast::Expr) -> R<Failure> {
        if err.as_name().is_none() {
            return Err(IrError::error("E-GUARD-FORM", err.span, "the error of a clause is a name"));
        }
        self.lower_failure(cx, err)
    }
}

/// The failure `name`, which says nothing more.
pub(crate) fn refusal(name: &str, span: Span) -> Failure {
    Failure { error: ErrorRef { name: name.to_string(), ty: None, span }, args: Args::default() }
}
