//! `const` and `state`.

use super::params::body_value;
use crate::error::IrError;
use crate::ids::*;
use crate::lower::Lowerer;
use crate::lower::cx::{BodyKind, Cx, R};
use crate::program::*;
use crate::ty::Ty;
use spec_lang_syntax::ast;

impl Lowerer {
    pub(super) fn declare_const(&mut self, info: DeclInfo) -> DeclRef {
        let p = Self::placeholder(info.span);
        self.prog.consts.push(ConstDecl { info, ty: None, value: p });
        DeclRef::Const(ConstId(next_id(self.prog.consts.len() - 1)))
    }

    pub(super) fn const_signature(&mut self, c: ConstId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        if let Some(r) = &decl.result {
            if r.sep == ast::ResultSep::Arrow {
                return Err(IrError::error("E-TYPE-MISMATCH", r.ty.span, "the type of a const is written `: T`")
                    .with_expected(":", "->"));
            }
            self.prog.consts[c.index()].ty = Some(self.lower_ty(m, &r.ty)?);
        }
        Ok(())
    }

    pub(super) fn const_body(&mut self, c: ConstId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        let v =
            body_value(decl).ok_or_else(|| IrError::error("E-TYPE-MISMATCH", decl.span, "a const needs a value"))?;
        self.prog.consts[c.index()].value = self.lower_value(&mut Cx::new(m, BodyKind::Value), v)?;
        Ok(())
    }

    pub(super) fn declare_state(&mut self, info: DeclInfo) -> DeclRef {
        self.prog.states.push(StateDecl { info, ty: Ty::Unit, init: None, access: Vec::new() });
        DeclRef::State(StateId(next_id(self.prog.states.len() - 1)))
    }

    pub(super) fn state_signature(&mut self, s: StateId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        let ty = match &decl.result {
            Some(r) if r.sep == ast::ResultSep::Colon => self.lower_ty(m, &r.ty)?,
            _ => {
                return Err(IrError::error("E-TYPE-MISMATCH", decl.span, "a state needs a type: `state x: T;`"));
            }
        };
        self.prog.states[s.index()].ty = ty;
        Ok(())
    }

    pub(super) fn state_body(&mut self, s: StateId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        if let Some(v) = body_value(decl) {
            self.prog.states[s.index()].init = Some(self.lower_value(&mut Cx::new(m, BodyKind::Value), v)?);
        }
        Ok(())
    }
}
