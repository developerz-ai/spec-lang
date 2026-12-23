//! `rule`.

use super::params::{body_value, foreign_body, prefix_at};
use crate::error::IrError;
use crate::ids::*;
use crate::lower::Lowerer;
use crate::lower::cx::{Body, R};
use crate::lower::note::note_args;
use crate::program::*;
use spec_lang_syntax::ast::{self, ExprKind as AK, Tail};

impl Lowerer {
    pub(super) fn declare_rule(&mut self, info: DeclInfo) -> DeclRef {
        let p = Self::placeholder(info.span);
        self.prog.rules.push(RuleDecl {
            info,
            params: Vec::new(),
            result: None,
            guards: Vec::new(),
            body: p,
            uses: Vec::new(),
            triggers: Vec::new(),
            foreign: None,
        });
        DeclRef::Rule(RuleId(next_id(self.prog.rules.len() - 1)))
    }

    pub(super) fn rule_signature(&mut self, r: RuleId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        let params = self.lower_params(m, decl)?;
        let result = self.lower_result(m, decl)?;
        let x = &mut self.prog.rules[r.index()];
        x.params = params;
        x.result = result;
        Ok(())
    }

    pub(super) fn rule_body(&mut self, r: RuleId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        let mut cx = self.params_cx(m, Body::Rule, &decl.params);
        let mut guards = Vec::new();
        for (_, args) in note_args(&decl.notes, "guard") {
            for a in args {
                let at = format!("guard[{}]", guards.len());
                let AK::Else(cond, err) = &a.value.kind else {
                    return Err(IrError::error("E-GUARD-FORM", a.span, "a guard clause is `condition else Error`")
                        .with_at(at)
                        .with_edit(a.span, format!("{} else Refused", self.prog.snippet(a.span))));
                };
                let Some(error) = err.as_name() else {
                    return Err(
                        IrError::error("E-GUARD-FORM", err.span, "the error of a guard clause is a name").with_at(at)
                    );
                };
                let cond = self.lower_expr(&mut cx, cond).map_err(|e| e.with_at(at))?;
                guards.push(Guard { cond, error: error.to_string(), span: a.span });
            }
        }
        let uses = self.uses_of(m, decl)?;
        let triggers = self.triggers_of(m, decl)?;
        let (body, foreign) = match &decl.tail {
            Tail::Body(ast::Body::Foreign { lang, symbol }) => foreign_body(self.foreign(lang, symbol)?),
            _ => {
                let v = body_value(decl)
                    .ok_or_else(|| IrError::unsupported(decl.span, "a `rule` without a define body"))?;
                let body =
                    self.lower_value(&mut cx, v).map_err(|e| if e.at.is_none() { e } else { prefix_at(e, "body") })?;
                (body, None)
            }
        };
        let x = &mut self.prog.rules[r.index()];
        x.guards = guards;
        x.uses = uses;
        x.triggers = triggers;
        x.body = body;
        x.foreign = foreign;
        Ok(())
    }
}
