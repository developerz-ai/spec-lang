//! `type`: which of its four forms it is (pass 4), and the types it is made of.

use super::params::{body_expr, new_field};
use crate::error::IrError;
use crate::ids::*;
use crate::lower::Lowerer;
use crate::lower::cx::{BodyKind, Cx, R};
use crate::lower::reserved::{REPLICATED, reserved};
use crate::lower::scope::Binding;
use crate::lower::ty::is_nothing;
use crate::names::NameTarget;
use crate::num::Word;
use crate::program::*;
use crate::ty::{TraceSet, Ty};
use spec_lang_syntax::ast::{self, BinOp as AstBin, ExprKind as AK, Tail};
use spec_lang_syntax::{FileId, Span};
use std::path::Path;

/// Module 0, `core`, with the two sums that no source can write yet: `Option` and `Result`.
pub(crate) fn add_core(prog: &mut Program) {
    let span = Span::new(FileId(u32::MAX), 0, 0);
    let mut core = Module::new(ModuleId(0), "core".into(), String::new(), None);
    core.library = Some("core".into());
    core.decls = vec![DeclRef::Type(TypeId(0)), DeclRef::Type(TypeId(1))];
    prog.modules.push(core);
    let info = |name: &str| DeclInfo { is_pub: true, ..DeclInfo::new(ModuleId(0), name, span, span) };
    let field = |name: &str| Field { name: name.into(), ty: Ty::Unit, default: None, labels: Vec::new(), span };
    let some = Variant { name: "Some".into(), fields: vec![field("value")], span };
    let none = Variant { name: "none".into(), fields: Vec::new(), span };
    prog.types.push(TypeDecl {
        info: info("Option"),
        generics: Vec::new(),
        def: TypeDef::Sum(vec![some, none]),
        tenant: None,
    });
    prog.option_type = TypeId(0);
    let ok = Variant { name: "Ok".into(), fields: vec![field("value")], span };
    let err = Variant { name: "Err".into(), fields: vec![field("error")], span };
    prog.types.push(TypeDecl {
        info: info("Result"),
        generics: Vec::new(),
        def: TypeDef::Sum(vec![ok, err]),
        tenant: None,
    });
    prog.result_type = TypeId(1);
}

impl Lowerer {
    pub(crate) fn declare_type(&mut self, info: DeclInfo) -> DeclRef {
        self.prog.types.push(TypeDecl { info, generics: Vec::new(), def: TypeDef::Alias(Ty::Unit), tenant: None });
        DeclRef::Type(TypeId(next_id(self.prog.types.len() - 1)))
    }

    /// Pass 4: what a `type` declaration is. Sum variants enter the scope here.
    pub(crate) fn classify_type(&mut self, t: TypeId, decl: &ast::Decl) {
        let m = self.prog.ty(t).info.module;
        if decl.name.name == REPLICATED {
            let form = format!("a type `{REPLICATED}`: the name is kept, and it");
            self.err(reserved(decl.name.span, form, "call yours something else"));
            return;
        }
        self.prog.types[t.index()].generics.clone_from(&self.generics);
        let body = match (&decl.params, &decl.tail) {
            (Some(_), Tail::Semi | Tail::Children(_)) => {
                self.prog.types[t.index()].def = TypeDef::Record(Vec::new());
                return;
            }
            (None, Tail::Body(ast::Body::Value(ast::Value::Expr(e)))) => e,
            _ => {
                self.err(no_form(decl));
                return;
            }
        };
        let mut alts = Vec::new();
        flatten_bar(body, &mut alts);
        // The name of a rule is the set of its events, so one says that all of them are: `type Loss = tank.down;`.
        let cx = Cx::new(m, BodyKind::Value);
        let is_rule = |a: &&ast::Expr| matches!(self.binding_of(&cx, a), Some(Ok(Binding::Decl(DeclRef::Rule(_)))));
        if alts.iter().any(is_rule) {
            self.prog.types[t.index()].def = TypeDef::Rules(TraceSet::default());
            return;
        }
        // One name is an alias, lowered in pass 6; `file(path: Text)` is a sum of one variant, for no type is a call.
        if alts.len() == 1 && !matches!(alts[0].kind, AK::Call(..)) {
            return;
        }
        // No variant is written `a.b`, so one such name says that all of them are rules and rule sets.
        let dotted = |a: &&ast::Expr| matches!(a.kind, AK::Field(..));
        if alts.iter().any(dotted) && alts.iter().all(|a| dotted(a) || a.as_name().is_some()) {
            self.prog.types[t.index()].def = TypeDef::Rules(TraceSet::default());
            return;
        }
        if self.is_union(m, &alts) {
            let e = self.no_union(m, body.span, &alts, true);
            self.err(e);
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
                        self.err(no_variant(alt));
                        return;
                    }
                },
                _ => {
                    self.err(no_variant(alt));
                    return;
                }
            };
            let tag = next_id(variants.len());
            self.sigs.insert(crate::expr::Callee::Variant(t, tag), sig);
            if let AK::Call(_, args) = &alt.kind {
                self.written.insert(crate::expr::Callee::Variant(t, tag), args.iter().map(|a| a.span).collect());
            }
            if self.scopes.own[m.index()].insert(name.clone(), Binding::Variant(t, tag)).is_some() {
                self.err(IrError::error("E-NAME-AMBIG", span, format!("{name} is declared twice")));
            }
            self.record(span, NameTarget::Variant(t, tag));
            variants.push(Variant { name, fields: Vec::new(), span });
        }
        self.first_letters(m, &variants);
        self.prog.types[t.index()].def = TypeDef::Sum(variants);
    }

    /// A variant begins with a capital letter, so that a pattern can tell a misspelt one from a name it binds. The sums
    /// that a note or a call takes as a word, `floor` or `wrap`, are all small instead: those of a `vocab.slg`, and of a
    /// module that declares notes.
    fn first_letters(&mut self, m: ModuleId, variants: &[Variant]) {
        let Some(first) = variants.first() else { return };
        let file = self.prog.sources.get(first.span.file).map_or("", |f| f.path.as_str());
        let has_words = Path::new(file).ends_with("vocab.slg") || self.prog.notes.iter().any(|n| n.info.module == m);
        let small = has_words && !is_capital(&first.name);
        for v in variants.iter().filter(|v| is_capital(&v.name) == small) {
            let (is, name) = if small { ("small", snake(&v.name)) } else { ("capital", pascal(&v.name)) };
            let why = if small {
                "the variants of a sum are all small or all capital"
            } else {
                "a small name in a pattern is a new one"
            };
            self.err(
                IrError::error("E-NAME-KIND", v.span, format!("the variant `{}` begins with a {is} letter", name))
                    .with_expected(name.clone(), v.name.clone())
                    .with_note(why)
                    .with_edit(v.span, name),
            );
        }
    }

    pub(super) fn type_signature(&mut self, t: TypeId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        let def = std::mem::replace(&mut self.prog.types[t.index()].def, TypeDef::Alias(Ty::Unit));
        let def = match def {
            TypeDef::Record(_) => match self.prog.device_of(t) {
                Some(d) => TypeDef::Record(self.registers(d, m, decl)?),
                None if self.prog.layout_of(t).is_some() => TypeDef::Record(self.layout_fields(t, m, decl)?),
                None => TypeDef::Record(self.lower_fields(m, decl.params.as_deref().unwrap_or(&[]))?),
            },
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
                                labels: Vec::new(),
                                span: a.span,
                            });
                        }
                        v.fields = fields;
                    }
                }
                TypeDef::Sum(variants)
            }
            // Known since pass 5.
            TypeDef::Rules(set) => TypeDef::Rules(set),
            TypeDef::Alias(_) => match body_expr(decl) {
                Some(b) => TypeDef::Alias(self.lower_ty(m, b)?),
                None => return Err(no_form(decl)),
            },
        };
        self.prog.types[t.index()].def = def;
        self.prog.types[t.index()].tenant = self.tenant_of(t, m, decl)?;
        Ok(())
    }
}

impl Lowerer {
    /// Whether something between the `|` is a value or a type that is there already, or all of it names types of the
    /// language, `none` beside them: `Int | Text`, `Text | none`.
    fn is_union(&self, m: ModuleId, alts: &[&ast::Expr]) -> bool {
        let is_declared = |a: &&ast::Expr| {
            let Some(name) = a.as_name() else { return matches!(a.kind, AK::Index(..)) };
            self.generics.iter().any(|g| g.name == name)
                || matches!(self.scopes.lookup(m, name), Ok(Binding::Decl(DeclRef::Type(_))))
        };
        let is_value = |a: &&ast::Expr| {
            matches!(a.kind, AK::Text(_) | AK::Num(_) | AK::Binary(AstBin::RangeIncl | AstBin::RangeExcl, ..))
        };
        let is_type = |a: &&ast::Expr| is_of_language(a) || a.as_name().is_some_and(is_nothing);
        alts.len() > 1 && (alts.iter().any(|a| is_declared(a) || is_value(a)) || alts.iter().all(is_type))
    }
}

/// Whether `e` names a type that every program has.
fn is_of_language(e: &ast::Expr) -> bool {
    const SCALARS: [&str; 11] =
        ["Bool", "Int", "Text", "Bytes", "Time", "Date", "Float", "Decimal", "Money", "Url", "Token"];
    e.as_name().is_some_and(|n| SCALARS.contains(&n) || Word::named(n).is_some())
}

fn no_variant(alt: &ast::Expr) -> IrError {
    IrError::error(
        "E-TYPE-MISMATCH",
        alt.span,
        "between the `|` of a type stand its variants, each a name, with data or without",
    )
    .with_note("`type Size = Small | Large(by: Int);`")
}

fn no_form(decl: &ast::Decl) -> IrError {
    IrError::error("E-KIND-FORM", decl.span, "a `type` has fields in parentheses, or a type or its variants behind `=`")
        .with_expected("`type Seat(row: Int);`, `type Row = 1..=9;` or `type Size = Small | Large;`", "neither")
}

fn is_capital(name: &str) -> bool {
    name.starts_with(char::is_uppercase)
}

/// `on_hold` as `OnHold`.
fn pascal(name: &str) -> String {
    let word = |w: &str| {
        let mut rest = w.chars();
        rest.next().into_iter().flat_map(char::to_uppercase).chain(rest).collect::<String>()
    };
    name.split('_').map(word).collect()
}

/// `OnHold` as `on_hold`.
pub(super) fn snake(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push('_');
        }
        out.extend(c.to_lowercase());
    }
    out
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
