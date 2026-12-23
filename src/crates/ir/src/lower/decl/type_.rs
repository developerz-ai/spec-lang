//! `type`: which of its four forms it is (pass 4), and the types it is made of.

use super::params::{body_expr, new_field};
use crate::error::IrError;
use crate::ids::*;
use crate::lower::Lowerer;
use crate::lower::cx::R;
use crate::lower::scope::Binding;
use crate::names::NameTarget;
use crate::program::*;
use crate::ty::Ty;
use spec_lang_syntax::ast::{self, BinOp as AstBin, ExprKind as AK, Tail};
use spec_lang_syntax::{FileId, Span};

/// The built-in module 0, `core`, holding `Option` and `Result`.
pub(crate) fn add_core(prog: &mut Program) {
    let span = Span::new(FileId(u32::MAX), 0, 0);
    prog.modules.push(Module {
        id: ModuleId(0),
        name: "core".into(),
        path: String::new(),
        uses: Vec::new(),
        vocabularies: Vec::new(),
        decls: vec![DeclRef::Type(TypeId(0)), DeclRef::Type(TypeId(1))],
        library: None,
        ast: None,
    });
    let info = DeclInfo {
        module: ModuleId(0),
        name: "Option".into(),
        span,
        name_span: span,
        is_pub: true,
        why: None,
        why_span: None,
    };
    let some = Variant {
        name: "Some".into(),
        fields: vec![Field { name: "value".into(), ty: Ty::Unit, default: None, span }],
        span,
    };
    let none = Variant { name: "none".into(), fields: Vec::new(), span };
    prog.types.push(TypeDecl { info: info.clone(), def: TypeDef::Sum(vec![some, none]) });
    prog.option_type = TypeId(0);
    let field = |name: &str| Field { name: name.into(), ty: Ty::Unit, default: None, span };
    let ok = Variant { name: "Ok".into(), fields: vec![field("value")], span };
    let err = Variant { name: "Err".into(), fields: vec![field("error")], span };
    prog.types.push(TypeDecl { info: DeclInfo { name: "Result".into(), ..info }, def: TypeDef::Sum(vec![ok, err]) });
    prog.result_type = TypeId(1);
}

impl Lowerer {
    pub(super) fn declare_type(&mut self, info: DeclInfo) -> DeclRef {
        self.prog.types.push(TypeDecl { info, def: TypeDef::Alias(Ty::Unit) });
        DeclRef::Type(TypeId(next_id(self.prog.types.len() - 1)))
    }

    /// Pass 4: what a `type` declaration is. Sum variants enter the scope here.
    pub(crate) fn classify_type(&mut self, t: TypeId, decl: &ast::Decl) {
        let m = self.prog.ty(t).info.module;
        let body = match (&decl.params, &decl.tail) {
            (Some(_), Tail::Semi) => {
                self.prog.types[t.index()].def = TypeDef::Record(Vec::new());
                return;
            }
            (None, Tail::Body(ast::Body::Value(ast::Value::Expr(e)))) => e,
            _ => {
                self.err(IrError::unsupported(decl.span, "this form of `type`"));
                return;
            }
        };
        let mut alts = Vec::new();
        flatten_bar(body, &mut alts);
        if alts.len() == 1 {
            return; // an alias, lowered in pass 5
        }
        if alts.iter().all(|a| matches!(a.kind, AK::Field(..))) {
            self.prog.types[t.index()].def = TypeDef::Rules(Vec::new());
            return;
        }
        let mut variants = Vec::new();
        for alt in alts {
            let (name, span, sig) = match &alt.kind {
                AK::Name(n) => (n.clone(), alt.span, Vec::new()),
                AK::Call(callee, args) => match callee.as_name() {
                    Some(n) => (
                        n.to_string(),
                        callee.span,
                        args.iter()
                            .map(|a| (a.name.as_ref().map(|i| i.name.clone()).unwrap_or_default(), false))
                            .collect(),
                    ),
                    None => {
                        self.err(IrError::unsupported(alt.span, "this alternative of a sum type"));
                        return;
                    }
                },
                _ => {
                    self.err(IrError::unsupported(alt.span, "an alternative that is neither a variant nor a rule"));
                    return;
                }
            };
            if let Ok(Binding::Decl(DeclRef::Type(_))) = self.scopes.lookup(m, &name) {
                self.err(IrError::unsupported(span, format!("a union of existing types ({name} is a type)")));
                return;
            }
            let tag = next_id(variants.len());
            self.sigs.insert(crate::expr::Callee::Variant(t, tag), sig);
            if self.scopes.own[m.index()].insert(name.clone(), Binding::Variant(t, tag)).is_some() {
                self.err(IrError::error("E-NAME-AMBIG", span, format!("{name} is declared twice")));
            }
            self.record(span, NameTarget::Variant(t, tag));
            variants.push(Variant { name, fields: Vec::new(), span });
        }
        self.prog.types[t.index()].def = TypeDef::Sum(variants);
    }

    pub(super) fn type_signature(&mut self, t: TypeId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        let def = std::mem::replace(&mut self.prog.types[t.index()].def, TypeDef::Alias(Ty::Unit));
        let def = match def {
            TypeDef::Record(_) => TypeDef::Record(self.lower_fields(m, decl.params.as_deref().unwrap_or(&[]))?),
            TypeDef::Sum(mut variants) => {
                let body = body_expr(decl);
                let mut alts = Vec::new();
                if let Some(b) = body {
                    flatten_bar(b, &mut alts);
                }
                for (v, alt) in variants.iter_mut().zip(alts) {
                    if let AK::Call(_, args) = &alt.kind {
                        let mut fields = Vec::new();
                        for a in args {
                            let Some(n) = &a.name else {
                                return Err(IrError::error(
                                    "E-TYPE-MISMATCH",
                                    a.span,
                                    "a variant field is `name: Type`",
                                ));
                            };
                            fields.push(Field {
                                name: new_field(&fields, n)?,
                                ty: self.lower_ty(m, &a.value)?,
                                default: None,
                                span: a.span,
                            });
                        }
                        v.fields = fields;
                    }
                }
                TypeDef::Sum(variants)
            }
            TypeDef::Rules(_) => match body_expr(decl) {
                Some(b) => TypeDef::Rules(self.rule_set(m, b)?),
                None => TypeDef::Rules(Vec::new()),
            },
            TypeDef::Alias(_) => match body_expr(decl) {
                Some(b) => TypeDef::Alias(self.lower_ty(m, b)?),
                None => return Err(IrError::unsupported(decl.span, "this form of `type`")),
            },
        };
        self.prog.types[t.index()].def = def;
        Ok(())
    }
}

/// The alternatives of `a | b | c`.
pub(crate) fn flatten_bar<'e>(e: &'e ast::Expr, out: &mut Vec<&'e ast::Expr>) {
    match &e.kind {
        AK::Binary(AstBin::Bar, l, r) => {
            flatten_bar(l, out);
            flatten_bar(r, out);
        }
        _ => out.push(e),
    }
}
