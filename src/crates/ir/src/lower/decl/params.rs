//! What declarations of several kinds share: fields, parameters, a result, a body.

use crate::error::IrError;
use crate::ids::ModuleId;
use crate::lower::Lowerer;
use crate::lower::cx::{BodyKind, Cx, R};
use crate::lower::library::form;
use crate::name::Name;
use crate::native::Native;
use crate::program::*;
use crate::ty::Ty;
use spec_lang_syntax::ast::{self, Tail};

impl Lowerer {
    pub(super) fn lower_fields(&mut self, m: ModuleId, params: &[ast::Param]) -> R<Vec<Field>> {
        let mut out = Vec::new();
        for p in params {
            if let Some(n) = p.notes.first() {
                return Err(IrError::unsupported(n.span, "notes on fields"));
            }
            let Some(ty) = &p.ty else {
                return Err(IrError::error("E-TYPE-MISMATCH", p.span, format!("field `{}` needs a type", p.name.name)));
            };
            let ty = self.lower_ty(m, ty)?;
            let default = match &p.default {
                Some(d) => Some(self.lower_expr(&mut Cx::new(m, BodyKind::Value), d)?),
                None => None,
            };
            out.push(Field { name: new_field(&out, &p.name)?, ty, default, labels: Vec::new(), span: p.span });
        }
        Ok(out)
    }

    pub(crate) fn lower_params(&mut self, m: ModuleId, decl: &ast::Decl) -> R<Vec<Param>> {
        let mut out = Vec::new();
        let mut cx = Cx::new(m, BodyKind::Value);
        for p in decl.params.iter().flatten() {
            without_notes(p)?;
            let Some(ty) = &p.ty else {
                return Err(IrError::error(
                    "E-TYPE-MISMATCH",
                    p.span,
                    format!("parameter `{}` needs a type", p.name.name),
                ));
            };
            let ty = self.lower_ty(m, ty)?;
            let default = match &p.default {
                Some(d) => Some(self.lower_default(&mut cx, d)?),
                None => None,
            };
            self.bind_local(&mut cx, &p.name.name, false, p.name.span)?;
            out.push(Param {
                name: Name::new(&p.name.name),
                mode: Mode::Val,
                ty,
                default,
                labels: Vec::new(),
                span: p.span,
            });
        }
        Ok(out)
    }

    pub(crate) fn lower_result(&mut self, m: ModuleId, decl: &ast::Decl) -> R<Option<Ty>> {
        match &decl.result {
            None => Ok(None),
            Some(r) if r.sep == ast::ResultSep::Arrow => Ok(Some(self.lower_ty(m, &r.ty)?)),
            Some(r) => {
                Err(IrError::error("E-TYPE-MISMATCH", r.ty.span, "a result is written `-> T`").with_expected("->", ":"))
            }
        }
    }

    pub(super) fn params_cx(&self, m: ModuleId, body: BodyKind, params: &Option<Vec<ast::Param>>) -> Cx {
        let mut cx = Cx::new(m, body);
        for p in params.iter().flatten() {
            self.push_local(&mut cx, &p.name.name, false, p.name.span);
        }
        cx
    }

    /// `foreign <lang> "<symbol>"`, kept as written for the backends.
    fn foreign(&self, lang: &ast::Ident, symbol: &ast::TextLit) -> R<Foreign> {
        let span = lang.span.to(symbol.span);
        if symbol.prefix.is_some() || symbol.raw.contains(['\\', '{']) {
            return Err(IrError::unsupported(span, "a foreign symbol with a prefix, an escape or interpolation"));
        }
        Ok(Foreign { lang: lang.name.clone(), symbol: symbol.raw.clone(), span })
    }

    /// The body `foreign <lang> "<symbol>"` is. In the files of a library three languages are none of a backend but
    /// the stages of the toolchain, which knows the meaning by its symbol.
    pub(crate) fn foreign_body(&self, m: ModuleId, lang: &ast::Ident, symbol: &ast::TextLit) -> R<Body> {
        let f = self.foreign(lang, symbol)?;
        if !Native::is_stage(&f.lang) {
            return Ok(Body::Foreign(f));
        }
        if self.prog.module(m).library.is_none() {
            return Err(form(f.span, format!("`{f}`: only a library names a meaning of the toolchain")));
        }
        let native = Native::find(&f.lang, &f.symbol);
        native.map(Body::Native).ok_or_else(|| form(f.span, format!("the toolchain knows no `{f}`")))
    }
}

/// A label on a parameter has no meaning yet.
pub(super) fn without_notes(p: &ast::Param) -> R<()> {
    p.notes.first().map_or(Ok(()), |n| Err(IrError::unsupported(n.span, "notes on parameters")))
}

/// The name of a field none of `fields` has.
pub(super) fn new_field(fields: &[Field], name: &ast::Ident) -> R<Name> {
    if fields.iter().any(|f| f.name == name.name) {
        return Err(IrError::error("E-NAME-AMBIG", name.span, format!("field `{}` is declared twice", name.name)));
    }
    Ok(Name::new(&name.name))
}

pub(super) fn body_value(decl: &ast::Decl) -> Option<&ast::Value> {
    match &decl.tail {
        Tail::Body(ast::Body::Value(v)) => Some(v),
        _ => None,
    }
}

pub(crate) fn body_expr(decl: &ast::Decl) -> Option<&ast::Expr> {
    match body_value(decl) {
        Some(ast::Value::Expr(e)) => Some(e),
        _ => None,
    }
}

pub(super) fn prefix_at(mut e: IrError, prefix: &str) -> IrError {
    e.at = Some(match e.at.take() {
        Some(a) => format!("{prefix}.{a}"),
        None => prefix.to_string(),
    });
    e
}
