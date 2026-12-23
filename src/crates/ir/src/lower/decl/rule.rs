//! `rule`.

use super::params::{body_value, prefix_at};
use crate::error::IrError;
use crate::expr::{Args, ErrorRef, Failure};
use crate::ids::*;
use crate::lower::Lowerer;
use crate::lower::cx::{BodyKind, Cx, R};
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
        let result = self.lower_result(m, decl)?;
        let x = &mut self.prog.rules[r.index()];
        x.generics.clone_from(&self.generics);
        x.params = params;
        x.result = result;
        Ok(())
    }

    pub(super) fn rule_body(&mut self, r: RuleId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        let kind = self.prog.rule(r).kind;
        let body = if kind == RuleKind::Task { BodyKind::Task } else { BodyKind::Rule };
        let mut cx = self.params_cx(m, body, &decl.params);
        let mut access = Vec::new();
        for clause in clauses(&decl.notes, "access") {
            let at = format!("access[{}]", access.len());
            // Who may call is asked by itself: what a clause binds is gone behind it.
            let mark = cx.mark();
            access.push(self.access_clause(&mut cx, clause).map_err(|e| e.with_at(at))?);
            cx.pop_to(mark);
        }
        let idempotent = self.idempotent_of(&mut cx, decl)?;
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
        let within = self.within_of(m, decl)?;
        for t in &triggers {
            if let Trigger::Event { event, span } = t {
                self.listen(r, *event, *span)?;
            }
        }
        let body = match &decl.tail {
            Tail::Body(ast::Body::Foreign { lang, symbol }) => self.foreign_body(m, lang, symbol)?,
            _ => {
                let v = body_value(decl).ok_or_else(|| {
                    IrError::unsupported(decl.span, format!("a `{}` without a define body", kind.as_str()))
                })?;
                let body = self.lower_value(&mut cx, v);
                Body::Define(body.map_err(|e| if e.at.is_none() { e } else { prefix_at(e, "body") })?)
            }
        };
        let x = &mut self.prog.rules[r.index()];
        x.access = access;
        x.idempotent = idempotent;
        x.guards = guards;
        x.uses = uses;
        x.entries = entries;
        x.fails = fails;
        x.triggers = triggers;
        x.retry = retry;
        x.budget.within = within;
        x.body = body;
        Ok(())
    }

    /// `condition else Error` of a `@guard`.
    fn guard_clause(&mut self, cx: &mut Cx, clause: &ast::Expr) -> R<Guard> {
        let AK::Else(cond, err) = &clause.kind else {
            return Err(IrError::error("E-GUARD-FORM", clause.span, "a guard clause is `condition else Error`")
                .with_edit(clause.span, format!("{} else Refused", self.prog.snippet(clause.span))));
        };
        let error = self.clause_error(cx, err)?;
        let cond = self.lower_condition(cx, cond)?;
        Ok(Guard { cond, error, span: clause.span })
    }

    /// The error behind the `else` of a clause: what `fail` of that name raises.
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
