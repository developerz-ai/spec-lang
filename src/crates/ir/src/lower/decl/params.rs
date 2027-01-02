//! What declarations of several kinds share: fields, parameters, a result, a body.

use super::type_::snake;
use crate::error::IrError;
use crate::expr::{Expr, ExprKind};
use crate::ids::ModuleId;
use crate::lower::Lowerer;
use crate::lower::cx::{BodyKind, Cx, R};
use crate::lower::library::form;
use crate::lower::reserved::reserved;
use crate::lower::ty::no_trace;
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
            let labels = self.labels_on(m, "field", p)?;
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
            out.push(Field { name: new_field(&out, &p.name)?, ty, default, labels, span: p.span });
        }
        Ok(out)
    }

    pub(crate) fn lower_params(&mut self, m: ModuleId, decl: &ast::Decl) -> R<Vec<Param>> {
        let mut out = Vec::new();
        let mut cx = Cx::new(m, BodyKind::Value);
        for p in decl.params.iter().flatten() {
            let labels = self.labels_on(m, "parameter", p)?;
            let Some(ty) = &p.ty else {
                return Err(IrError::error(
                    "E-TYPE-MISMATCH",
                    p.span,
                    format!("parameter `{0}` needs a type: `{0}: Int`", p.name.name),
                ));
            };
            let (mode, ty) = mode_of(ty);
            may_be(decl, p, mode)?;
            let ty = match self.traced(m, decl, p, ty)? {
                Some(trace) => trace,
                None => self.lower_ty(m, ty)?,
            };
            if mode == Mode::Own {
                ownable(&ty, p.span)?;
            }
            let twice = self.twice_on(m, p, &ty)?;
            let default = match &p.default {
                Some(d) => Some(self.lower_default(&mut cx, d)?),
                None => None,
            };
            let name = Name::new(&p.name.name);
            if self.bind_local(&mut cx, &name, false, p.name.span)? != name {
                let what = format!("a parameter `{name}` stands in the template of the kind and in this use of it");
                return Err(IrError::error("E-NAME-AMBIG", p.name.span, what)
                    .with_note("a call could mean either: call this one something else"));
            }
            out.push(Param { name, mode, ty, default, labels, by_default: LabelSet::NONE, twice, span: p.span });
        }
        Ok(out)
    }

    /// The type of `t: Trace[..]`, where the parameter may be a trace. `None` for any other parameter.
    fn traced(&mut self, m: ModuleId, decl: &ast::Decl, p: &ast::Param, ty: &ast::Expr) -> R<Option<Ty>> {
        let AK::Index(of, args) = &ty.kind else { return Ok(None) };
        // Of a type of the program that is called so it is the type.
        if of.as_name() != Some("Trace") || self.is_type(m, of) {
            return Ok(None);
        }
        match decl.kind.dotted().as_str() {
            "law" | "fn" => {
                let set = self.trace_set(m, ty, args).map(Ty::Trace);
                self.or_unknown(set).map(Some)
            }
            "test" => Err(no_trace(ty.span).with_note(format!(
                "a `test` goes the one way that it writes; what is so in every order is a law: \
                 `law {0}({1}: {2}) = {1}.states.all(w => ..);`",
                decl.name.name,
                p.name.name,
                self.prog.snippet(ty.span)
            ))),
            _ => Ok(None),
        }
    }

    /// The type of the result, and whether the caller owns it (`-> own T`).
    pub(crate) fn lower_owned_result(&mut self, m: ModuleId, decl: &ast::Decl) -> R<(Option<Ty>, bool)> {
        let Some(r) = decl.result.as_ref().filter(|r| r.sep == ast::ResultSep::Arrow) else {
            return Ok((self.lower_result(m, decl)?, false));
        };
        let (Mode::Own, of) = mode_of(&r.ty) else { return Ok((self.lower_result(m, decl)?, false)) };
        if !is_lent(decl) {
            return Err(altitude(r.ty.span, "gives back a value"));
        }
        let ty = self.lower_ty(m, of)?;
        ownable(&ty, r.ty.span)?;
        Ok((Some(ty), true))
    }

    pub(crate) fn lower_result(&mut self, m: ModuleId, decl: &ast::Decl) -> R<Option<Ty>> {
        match &decl.result {
            None => Ok(None),
            Some(r) if r.sep == ast::ResultSep::Arrow => match mode_of(&r.ty).0 {
                Mode::Val => Ok(Some(self.lower_ty(m, &r.ty)?)),
                Mode::Own => {
                    let what =
                        format!("only a rule gives an owned value, and this is of kind `{}`", decl.kind.dotted());
                    Err(IrError::error("E-EFFECT-KIND", r.ty.span, what))
                }
                Mode::Ref | Mode::Mut => {
                    let what = "a borrow ends with its call, so no call gives one back";
                    Err(IrError::error("E-PLACE-ESCAPE", r.ty.span, what))
                }
            },
            Some(r) => {
                let d =
                    IrError::error("E-TYPE-MISMATCH", r.ty.span, "a result is written `-> T`").with_expected("->", ":");
                let before = self.prog.sources.get(r.ty.span.file).and_then(|f| f.text.get(..r.ty.span.lo as usize));
                let colon = before.and_then(|text| text.rfind(':')).and_then(|at| u32::try_from(at).ok());
                Err(match colon {
                    Some(lo) => d.with_edit(Span { lo, hi: r.ty.span.lo, ..r.ty.span }, " -> "),
                    None => d,
                })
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
        let at = |e: IrError| if e.at.is_none() { e } else { prefix_at(e, "body") };
        match &decl.tail {
            Tail::Body(ast::Body::Machine(b)) => self
                .placed(at, |lw| lw.lower_block(cx, b))
                .map(|block| Body::Machine(Expr::new(ExprKind::Block(block), b.span))),
            Tail::Body(ast::Body::Value(v)) => self.placed(at, |lw| lw.lower_value(cx, v)).map(Body::Define),
            _ => {
                let kind = decl.kind.dotted();
                let now = "a hole stands where the body will: it runs until it is reached";
                let d = reserved(decl.span, format!("a `{kind}` without a body, for a prover to find one,"), now);
                let end = Span { lo: decl.span.hi.saturating_sub(1), ..decl.span };
                Err(d.with_edit(end, format!(" = ?{};", snake(&decl.name.name))))
            }
        }
    }

    /// `foreign <lang> "<symbol>"`, kept as written for the backends.
    fn foreign(&self, lang: &ast::Ident, symbol: &ast::TextLit) -> R<Foreign> {
        let span = lang.span.to(symbol.span);
        if symbol.prefix.is_some() || symbol.raw.contains(['\\', '{']) {
            let what = "a foreign symbol is written as it is: no prefix, no escape, no value in it";
            return Err(IrError::error("E-KIND-FORM", span, what));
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

/// Whether the body of `decl` may be handed places and owned values: the ones a backend answers for.
fn is_lent(decl: &ast::Decl) -> bool {
    matches!(decl.tail, Tail::Body(ast::Body::Machine(_) | ast::Body::Foreign { .. }))
}

fn altitude(span: Span, does: &str) -> IrError {
    let what = format!("`own` and `ref` are of `machine` and `foreign` bodies: this one {does}");
    IrError::error("E-ALTITUDE", span, what)
}

/// What is owned is counted by its type, so that has a name.
fn ownable(ty: &Ty, span: Span) -> R<()> {
    match ty {
        Ty::Named(_, args) if args.is_empty() => Ok(()),
        Ty::Named(..) => Err(IrError::error(
            "E-TYPE-MISMATCH",
            span,
            "`own` is of a type without type arguments: what is owned is counted by its name",
        )),
        _ => Err(IrError::error("E-TYPE-MISMATCH", span, "`own` is of a type that a `type` declares")
            .with_note("name it: `type Frame = u64;`")),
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
    let wrong = |code, what: &str| Err(IrError::error(code, p.span, what));
    match (mode, kind.as_str()) {
        (Mode::Val, _) => Ok(()),
        (_, "rule" | "fn") if p.default.is_some() => {
            wrong("E-KIND-FORM", "a parameter that takes a place has no default: every call names one")
        }
        (Mode::Mut, "rule") => Ok(()),
        (Mode::Mut, "fn") => wrong("E-EFFECT-KIND", "a fn changes nothing, so it takes no `mut`: a rule does"),
        (Mode::Ref, "rule" | "fn") | (Mode::Own, "rule") if is_lent(decl) => Ok(()),
        (Mode::Own, "fn") => wrong("E-EFFECT-KIND", "a fn keeps nothing, so it takes no `own`: a rule does"),
        (Mode::Own | Mode::Ref, "rule" | "fn") => Err(altitude(p.span, "takes the value")),
        _ => {
            let what = format!("`own`, `ref` and `mut` are of the parameters of a rule, and this is of kind `{kind}`");
            wrong("E-KIND-FORM", &what)
        }
    }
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
