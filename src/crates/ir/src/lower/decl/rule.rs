//! `rule`.

use super::params::{body_value, prefix_at};
use crate::error::IrError;
use crate::expr::{Args, ErrorRef, Failure};
use crate::ids::*;
use crate::lower::Lowerer;
use crate::lower::cx::{BodyKind, R};
use crate::lower::note::clauses;
use crate::program::*;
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
        let mut cx = self.params_cx(m, BodyKind::Rule, &decl.params);
        let idempotent = self.idempotent_of(&mut cx, decl)?;
        let mut guards = Vec::new();
        for clause in clauses(&decl.notes, "guard") {
            let at = format!("guard[{}]", guards.len());
            let AK::Else(cond, err) = &clause.kind else {
                return Err(IrError::error("E-GUARD-FORM", clause.span, "a guard clause is `condition else Error`")
                    .with_at(at)
                    .with_edit(clause.span, format!("{} else Refused", self.prog.snippet(clause.span))));
            };
            let Some(error) = err.as_name() else {
                return Err(
                    IrError::error("E-GUARD-FORM", err.span, "the error of a guard clause is a name").with_at(at)
                );
            };
            // What it binds is in scope of the clauses behind it, and of the body.
            let cond = self.lower_condition(&mut cx, cond).map_err(|e| e.with_at(at))?;
            let error = ErrorRef { name: error.to_string(), ty: None, span: err.span };
            guards.push(Guard { cond, error: Failure { error, args: Args::default() }, span: clause.span });
        }
        let uses = self.uses_of(m, &decl.notes)?;
        let triggers = self.triggers_of(m, decl)?;
        for t in &triggers {
            if let Trigger::Event { event, span } = t {
                self.listen(r, *event, *span)?;
            }
        }
        let body = match &decl.tail {
            Tail::Body(ast::Body::Foreign { lang, symbol }) => self.foreign_body(m, lang, symbol)?,
            _ => {
                let v = body_value(decl)
                    .ok_or_else(|| IrError::unsupported(decl.span, "a `rule` without a define body"))?;
                let body = self.lower_value(&mut cx, v);
                Body::Define(body.map_err(|e| if e.at.is_none() { e } else { prefix_at(e, "body") })?)
            }
        };
        let x = &mut self.prog.rules[r.index()];
        x.idempotent = idempotent;
        x.guards = guards;
        x.uses = uses;
        x.triggers = triggers;
        x.body = body;
        Ok(())
    }
}
