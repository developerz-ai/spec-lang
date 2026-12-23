//! `const` and `state`.

use super::params::body_value;
use crate::error::IrError;
use crate::expr::{Args, Callee, Expr, ExprKind};
use crate::ids::*;
use crate::lower::Lowerer;
use crate::lower::cx::{BodyKind, Cx, R};
use crate::program::*;
use crate::ty::Ty;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, ExprKind as AK};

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
                let d = IrError::error("E-TYPE-MISMATCH", decl.span, "a state needs a type: `state x: T;`");
                let ast::Tail::Body(ast::Body::Value(ast::Value::Expr(value))) = &decl.tail else { return Err(d) };
                let name = decl.name.span;
                let behind = Span { lo: name.hi, ..name };
                return Err(match &value.kind {
                    AK::Num(n) if n.bytes().all(|b| b.is_ascii_digit()) => d.with_edit(behind, ": Int"),
                    AK::Text(t) if t.prefix.is_none() => d.with_edit(behind, ": Text"),
                    AK::Name(n) if n == "true" || n == "false" => d.with_edit(behind, ": Bool"),
                    _ => d,
                });
            }
        };
        self.prog.states[s.index()].ty = ty;
        Ok(())
    }

    pub(super) fn state_body(&mut self, s: StateId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        if let Some(v) = body_value(decl) {
            self.prog.states[s.index()].init = Some(self.lower_value(&mut Cx::new(m, BodyKind::Value), v)?);
        }
        self.prog.states[s.index()].access = self.grants_of(s, m, decl)?;
        Ok(())
    }

    /// Pass 8: what each state starts as whose declaration says nothing. No type goes round in a circle any more.
    pub(crate) fn start_states(&mut self) {
        for i in 0..self.prog.states.len() {
            let s = &self.prog.states[i];
            if s.init.is_none() {
                self.prog.states[i].init = self.start_of(&s.ty, s.info.name_span);
            }
        }
    }

    /// What a state of this type starts as when nobody says: a record whose every field has a default that record, an
    /// array zeros. `None`: empty, if it can be.
    fn start_of(&self, ty: &Ty, span: Span) -> Option<Expr> {
        let made = |kind| Some(Expr::new(kind, span));
        match ty {
            Ty::Where(t, _) => self.start_of(t, span),
            Ty::Atomic(t) => match **t {
                Ty::Bool => made(ExprKind::Bool(false)),
                _ => made(ExprKind::Int(0)),
            },
            Ty::Named(t, args) => match &self.prog.ty(*t).def {
                TypeDef::Alias(of) => self.start_of(&of.subst(args), span),
                TypeDef::Record(fields) if fields.iter().all(|f| f.default.is_some()) => {
                    let (callee, args_of) = (Callee::Record(*t), Args::none(fields.len()));
                    made(ExprKind::Call { callee, targs: args.clone(), args: args_of })
                }
                TypeDef::Record(_) | TypeDef::Sum(_) | TypeDef::Rules(_) => None,
            },
            Ty::Array(item, _) => {
                let zero = self.zero_of(item, span).or_else(|| self.start_of(item, span));
                made(ExprKind::ArrayFill(Box::new(zero?)))
            }
            _ => None,
        }
    }

    /// The zero of a type whose values are one number or a `Bool`. Whether its claim holds of it is asked where the state
    /// starts.
    fn zero_of(&self, ty: &Ty, span: Span) -> Option<Expr> {
        match ty {
            Ty::Bool => Some(Expr::new(ExprKind::Bool(false), span)),
            Ty::Int | Ty::Word(_) | Ty::Float => Some(Expr::new(ExprKind::Int(0), span)),
            Ty::Where(t, _) => self.zero_of(t, span),
            Ty::Range(r) => self.zero_of(&r.base, span),
            Ty::Named(t, args) => match &self.prog.ty(*t).def {
                TypeDef::Alias(of) => self.zero_of(&of.subst(args), span),
                _ => None,
            },
            _ => None,
        }
    }
}
