//! `fn`.

use super::params::{body_value, foreign_body};
use crate::error::IrError;
use crate::expr::Callee;
use crate::ids::*;
use crate::lower::Lowerer;
use crate::lower::cx::{Body, R};
use crate::program::*;
use spec_lang_syntax::ast::{self, Tail};

impl Lowerer {
    pub(super) fn declare_fn(&mut self, info: DeclInfo) -> DeclRef {
        let p = Self::placeholder(info.span);
        self.prog.fns.push(FnDecl {
            info,
            params: Vec::new(),
            result: None,
            body: p,
            cases: Vec::new(),
            uses: Vec::new(),
            foreign: None,
        });
        DeclRef::Fn(FnId(next_id(self.prog.fns.len() - 1)))
    }

    pub(super) fn fn_signature(&mut self, f: FnId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        let params = self.lower_params(m, decl)?;
        let result = self.lower_result(m, decl)?;
        let x = &mut self.prog.fns[f.index()];
        x.params = params;
        x.result = result;
        Ok(())
    }

    pub(super) fn fn_body(&mut self, f: FnId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        let uses = self.uses_of(m, decl)?;
        let (body, foreign) = match &decl.tail {
            Tail::Body(ast::Body::Foreign { lang, symbol }) => foreign_body(self.foreign(lang, symbol)?),
            _ => {
                let mut cx = self.params_cx(m, Body::Fn, &decl.params);
                let v = body_value(decl).ok_or_else(|| {
                    IrError::unsupported(decl.span, "a `fn` without a define body (declared or machine)")
                })?;
                (self.lower_value(&mut cx, v)?, None)
            }
        };
        let sig = self.sigs.get(&Callee::Fn(f)).cloned().unwrap_or_default();
        let cases = self.lower_cases(m, &sig, decl)?;
        let x = &mut self.prog.fns[f.index()];
        x.body = body;
        x.cases = cases;
        x.uses = uses;
        x.foreign = foreign;
        Ok(())
    }
}
