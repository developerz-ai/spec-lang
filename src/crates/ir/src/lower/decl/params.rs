//! What declarations of several kinds share: fields, parameters, a result, a body.

use crate::error::IrError;
use crate::expr::{Expr, ExprKind};
use crate::ids::ModuleId;
use crate::lower::Lowerer;
use crate::lower::cx::{BodyKind, Cx, R};
use crate::lower::library::form;
use crate::name::Name;
use crate::native::Native;
use crate::program::*;
use crate::ty::Ty;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, ExprKind as AK, Tail, UnOp as AU};

impl Lowerer {
    pub(super) fn lower_fields(&mut self, m: ModuleId, params: &[ast::Param]) -> R<Vec<Field>> {
        let mut out = Vec::new();
        for p in params {
            if let Some(n) = p.notes.first() {
                return Err(IrError::unsupported(n.span, "notes on fields"));
            }
            let Some(ty) = &p.ty else {
                return Err(IrError::error(
                    "E-TYPE-MISMATCH",
                    p.span,
                    format!("field `{0}` needs a type: `{0}: Int`", p.name.name),
                ));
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
                    format!("parameter `{0}` needs a type: `{0}: Int`", p.name.name),
                ));
            };
            let (mode, ty) = mode_of(ty);
            may_be(decl, p, mode)?;
            let ty = self.lower_ty(m, ty)?;
            let default = match &p.default {
                Some(d) => Some(self.lower_default(&mut cx, d)?),
                None => None,
            };
            self.bind_local(&mut cx, &p.name.name, false, p.name.span)?;
            let name = Name::new(&p.name.name);
            out.push(Param { name, mode, ty, default, labels: Vec::new(), span: p.span });
        }
        Ok(out)
    }

    pub(crate) fn lower_result(&mut self, m: ModuleId, decl: &ast::Decl) -> R<Option<Ty>> {
        match &decl.result {
            None => Ok(None),
            Some(r) if r.sep == ast::ResultSep::Arrow => {
                if let (mode @ (Mode::Own | Mode::Ref | Mode::Mut), _) = mode_of(&r.ty) {
                    return Err(no_result(mode, r.ty.span));
                }
                Ok(Some(self.lower_ty(m, &r.ty)?))
            }
            Some(r) => {
                Err(IrError::error("E-TYPE-MISMATCH", r.ty.span, "a result is written `-> T`").with_expected("->", ":"))
            }
        }
    }

    /// The body of a declaration, its parameters in scope: `params` as written, `read` what they were read as. One
    /// that is `mut` is a place.
    pub(super) fn params_cx(
        &self,
        m: ModuleId,
        body: BodyKind,
        params: &Option<Vec<ast::Param>>,
        read: &[Param],
    ) -> Cx {
        let mut cx = Cx::new(m, body);
        for (p, x) in params.iter().flatten().zip(read) {
            self.push_local(&mut cx, &p.name.name, x.mode == Mode::Mut, p.name.span);
            cx.type_last(&x.ty);
        }
        cx
    }

    /// The body `= value`, or `= machine { }`.
    pub(super) fn written_body(&mut self, cx: &mut Cx, decl: &ast::Decl) -> R<Body> {
        let lowered = match &decl.tail {
            Tail::Body(ast::Body::Machine(b)) => {
                self.lower_block(cx, b).map(|block| Body::Machine(Expr::new(ExprKind::Block(block), b.span)))
            }
            Tail::Body(ast::Body::Value(v)) => self.lower_value(cx, v).map(Body::Define),
            _ => {
                let what = format!("a `{}` without a body", decl.kind.dotted());
                return Err(IrError::unsupported(decl.span, what));
            }
        };
        lowered.map_err(|e| if e.at.is_none() { e } else { prefix_at(e, "body") })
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

/// `-> ref T`, `-> mut T`, and `-> own T`, which is not built.
fn no_result(mode: Mode, span: Span) -> IrError {
    match mode {
        Mode::Own | Mode::Val => IrError::unsupported(span, "`own` on a result"),
        Mode::Ref | Mode::Mut => {
            IrError::error("E-PLACE-ESCAPE", span, "a borrow ends with its call, so no call gives one back")
        }
    }
}

/// `b: mut Bitmap`: how a parameter takes its argument, and the type behind the word that says it.
fn mode_of(ty: &ast::Expr) -> (Mode, &ast::Expr) {
    match &ty.kind {
        AK::Unary(AU::Own, of) => (Mode::Own, of),
        AK::Unary(AU::Ref, of) => (Mode::Ref, of),
        AK::Unary(AU::Mut, of) => (Mode::Mut, of),
        _ => (Mode::Val, ty),
    }
}

/// Whether the parameter `p` of `decl` may take its argument as `mode` says (card, Ownership).
fn may_be(decl: &ast::Decl, p: &ast::Param, mode: Mode) -> R<()> {
    let kind = decl.kind.dotted();
    let lent = matches!(decl.tail, Tail::Body(ast::Body::Machine(_) | ast::Body::Foreign { .. }));
    let wrong = |code, what: &str| Err(IrError::error(code, p.span, what));
    match (mode, kind.as_str()) {
        (Mode::Val, _) => Ok(()),
        (_, "rule" | "fn") if p.default.is_some() => {
            wrong("E-KIND-FORM", "a parameter that takes a place has no default: every call names one")
        }
        (Mode::Mut, "rule") => Ok(()),
        (Mode::Mut, "fn") => wrong("E-EFFECT-KIND", "a fn changes nothing, so it takes no `mut`: a rule does"),
        (Mode::Ref, "rule" | "fn") if lent => Ok(()),
        (Mode::Own, "rule") if lent => Err(IrError::unsupported(p.span, "`own` on a parameter")),
        (Mode::Own, "fn") => wrong("E-EFFECT-KIND", "a fn keeps nothing, so it takes no `own`: a rule does"),
        (Mode::Own | Mode::Ref, "rule" | "fn") => {
            wrong("E-ALTITUDE", "`own` and `ref` are of `machine` and `foreign` bodies: this one takes the value")
        }
        _ => {
            let what = format!("`own`, `ref` and `mut` are of the parameters of a rule, and this is of kind `{kind}`");
            wrong("E-KIND-FORM", &what)
        }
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
