//! `law`.

use super::params::body_value;
use crate::error::IrError;
use crate::ids::*;
use crate::lower::Lowerer;
use crate::lower::cx::{BodyKind, R};
use crate::program::*;
use crate::ty::Ty;
use spec_lang_syntax::ast;

impl Lowerer {
    pub(super) fn declare_law(&mut self, info: DeclInfo) -> DeclRef {
        let p = Self::placeholder(info.span);
        self.prog.laws.push(LawDecl { info, params: Vec::new(), given: Vec::new(), body: p });
        DeclRef::Law(LawId(next_id(self.prog.laws.len() - 1)))
    }

    pub(super) fn law_signature(&mut self, l: LawId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        let params = self.lower_params(m, decl)?;
        let traces = params.iter().filter(|p| matches!(p.ty, Ty::Trace(_))).count();
        if traces > 1 {
            return Err(IrError::error(
                "E-TYPE-MISMATCH",
                decl.name.span,
                "a law takes one `Trace[...]` parameter at most",
            )
            .with_expected("at most 1 trace parameter", traces.to_string()));
        }
        self.prog.laws[l.index()].params = params;
        Ok(())
    }

    pub(super) fn law_body(&mut self, l: LawId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        let given = self.lower_givens(m, decl)?;
        if let Some(g) = given.first()
            && self.prog.laws[l.index()].trace().is_none()
        {
            let what = "a law without a trace reads no state, so it starts from no world";
            return Err(IrError::error("E-NOTE-PLACE", g.span(), what)
                .with_note("one that speaks of what happens takes a trace: `t: Trace[..]`"));
        }
        self.prog.laws[l.index()].given = given;
        let mut cx = self.params_cx(m, BodyKind::Law, &decl.params, &self.prog.law(l).params);
        cx.traces(&self.prog.laws[l.index()].params);
        let v = body_value(decl).ok_or_else(|| IrError::error("E-TYPE-MISMATCH", decl.span, "a law needs a body"))?;
        self.prog.laws[l.index()].body = self.lower_value(&mut cx, v)?;
        Ok(())
    }
}
