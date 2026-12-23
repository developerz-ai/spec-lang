//! `fn`.

use super::params::{body_value, prefix_at};
use crate::error::IrError;
use crate::expr::Callee;
use crate::ids::*;
use crate::lower::Lowerer;
use crate::lower::cx::{BodyKind, R};
use crate::program::*;
use crate::ty::Generic;
use spec_lang_syntax::ast::{self, Tail};

impl Lowerer {
    pub(super) fn declare_fn(&mut self, info: DeclInfo, generics: Vec<Generic>) -> DeclRef {
        self.prog.fns.push(FnDecl { generics, ..FnDecl::new(info) });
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
        let mut cx = self.params_cx(m, BodyKind::Fn, &decl.params);
        cx.traces(&self.prog.fns[f.index()].params);
        // A `fn` writes nothing, so an entry in its note is refused as an effect it cannot have.
        let (uses, _) = self.uses_of(m, &mut cx, &decl.notes)?;
        let fails = self.errors_of(m, &decl.notes)?;
        let body = match &decl.tail {
            Tail::Body(ast::Body::Foreign { lang, symbol }) => self.foreign_body(m, lang, symbol)?,
            _ => {
                let v = body_value(decl).ok_or_else(|| {
                    IrError::unsupported(decl.span, "a `fn` without a define body (declared or machine)")
                })?;
                let body = self.lower_value(&mut cx, v);
                Body::Define(body.map_err(|e| if e.at.is_none() { e } else { prefix_at(e, "body") })?)
            }
        };
        let sig = self.sigs.get(&Callee::Fn(f)).cloned().unwrap_or_default();
        let cases = self.lower_cases(m, &sig, decl)?;
        let x = &mut self.prog.fns[f.index()];
        x.body = body;
        x.cases = cases;
        x.uses = uses;
        x.fails = fails;
        Ok(())
    }
}
