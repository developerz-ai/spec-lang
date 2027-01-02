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
        x.params = params;
        x.result = result;
        x.result_own = result_own;
        Ok(())
    }

    pub(super) fn rule_body(&mut self, r: RuleId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        let kind = self.prog.rule(r).kind;
        let body = if kind == RuleKind::Task { BodyKind::Task } else { BodyKind::Rule };
        let mut cx = self.params_cx(m, body, &decl.params, &self.prog.rule(r).params);
        let notes = self.rule_notes(r, m, &mut cx, decl);
        self.or(notes, None, || ())?;
        let body = match &decl.tail {
            Tail::Body(ast::Body::Foreign { lang, symbol }) => self.foreign_body(m, lang, symbol)?,
            _ => {
                cx.of_run = if kind == RuleKind::Task { OfRun::All } else { OfRun::Nothing };
                self.written_body(&mut cx, decl)?
            }
        };
        self.prog.rules[r.index()].body = body;
        Ok(())
    }

    /// What its notes ask, each with the names that those before it bind.
    fn rule_notes(&mut self, r: RuleId, m: ModuleId, cx: &mut Cx, decl: &ast::Decl) -> R<()> {
        let access = self.access_of(cx, decl);
        let access = self.part(access)?;
        cx.of_run = if self.prog.rule(r).kind == RuleKind::Task { OfRun::Due } else { OfRun::Nothing };
        let idempotent = self.idempotent_of(cx, decl);
        let idempotent = self.part(idempotent)?;
        cx.of_run = OfRun::Nothing;
        let (pre, post) = (self.pre_of(cx, &decl.notes), self.post_of(cx, &decl.notes));
        let (pre, post) = (self.part(pre)?, self.part(post)?);
        let mut guards = Vec::new();
        for clause in clauses(&decl.notes, "guard") {
            let at = format!("guard[{}]", guards.len());
            // What it binds is in scope of the clauses behind it, and of the body.
            let guard = self.placed(|e| e.with_at(at.clone()), |lw| lw.guard_clause(cx, clause)).map(Some);
            guards.extend(self.part(guard)?);
        }
        let uses = self.uses_of(m, cx, &decl.notes);
        let (uses, entries) = self.part(uses)?;
        let (fails, triggers) = (self.errors_of(m, &decl.notes), self.triggers_of(m, decl));
        let (fails, triggers) = (self.part(fails)?, self.part(triggers)?);
        let (retry, budget) = (self.retries_of(r, m, decl), self.budget_of(m, decl));
        let (retry, budget) = (self.part(retry)?, self.part(budget)?);
        for t in &triggers {
            if let Trigger::Event { event, span } = t {
                self.listen(r, *event, *span)?;
            }
        }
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
        if !is_path(name) {
            let what = "the error of a clause is a name, or a name with its data: `Full(cap)`";
            return Err(IrError::error("E-GUARD-FORM", err.span, what));
        }
        let error = self.lower_failure(cx, err)?;
        let cond = self.lower_condition(cx, cond)?;
        Ok(Guard { cond, error, span: clause.span })
    }

    /// The error behind the `else` of an `@access` clause, which tells nobody more than its name.
    pub(crate) fn clause_error(&mut self, cx: &mut Cx, err: &ast::Expr) -> R<Failure> {
        if !is_path(err) {
            return Err(IrError::error("E-GUARD-FORM", err.span, "the error of a clause is a name"));
        }
        self.lower_failure(cx, err)
    }
}

/// `Held` or `base.Held`.
fn is_path(e: &ast::Expr) -> bool {
    matches!(e.kind, AK::Name(_) | AK::Field(..))
}

/// The failure `name`, which says nothing more.
pub(crate) fn refusal(name: &str, span: Span) -> Failure {
    Failure { error: ErrorRef { name: name.to_string(), ty: None, span }, args: Args::default() }
}
