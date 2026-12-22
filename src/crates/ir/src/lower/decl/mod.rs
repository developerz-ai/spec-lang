//! Declarations. Pass 2 gives each a table entry and a name, pass 5 its signature, pass 6 its notes and body.
//! Here is which function does each step for which kind; the functions are in one file per kind.

mod app;
mod data;
mod func;
mod law;
mod params;
mod rule;
mod test;
mod type_;

pub(crate) use params::body_expr;
pub(crate) use type_::{add_core, flatten_bar};

use super::Lowerer;
use super::core::is_word;
use super::cx::R;
use super::note::why_of;
use super::scope::Binding;
use crate::error::IrError;
use crate::expr::{Expr, ExprKind};
use crate::ids::*;
use crate::names::NameTarget;
use crate::program::*;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, Tail};

impl Lowerer {
    fn placeholder(span: Span) -> Expr {
        Expr::new(ExprKind::Unit, span)
    }

    /// Pass 2: a table entry per declaration and its name in the module scope. Each entry, with its tree.
    pub(super) fn declare_module<'t>(&mut self, m: ModuleId, file: &'t ast::File) -> Vec<(DeclRef, &'t ast::Decl)> {
        let mut declared = Vec::new();
        for decl in &file.decls {
            if self.core && is_word(decl) {
                continue;
            }
            if let Some(d) = self.declare(m, decl) {
                let name = decl.name.name.clone();
                if self.scopes.own[m.index()].insert(name.clone(), Binding::Decl(d)).is_some() {
                    self.err(IrError::error("E-NAME-AMBIG", decl.name.span, format!("{name} is declared twice")));
                }
                self.record(decl.name.span, NameTarget::Decl(d));
                self.prog.modules[m.index()].decls.push(d);
                declared.push((d, decl));
            }
        }
        declared
    }

    fn declare(&mut self, m: ModuleId, decl: &ast::Decl) -> Option<DeclRef> {
        let kind = decl.kind.dotted();
        let (why, why_span) = match why_of(decl) {
            Ok(why) => why.unzip(),
            Err(e) => {
                self.err(e);
                (None, None)
            }
        };
        let info = DeclInfo {
            is_pub: decl.is_pub,
            why,
            why_span,
            ..DeclInfo::new(m, &decl.name.name, decl.span, decl.name.span)
        };
        if let Tail::Children(_) = decl.tail {
            self.err(IrError::unsupported(decl.span, format!("a {kind} with nested declarations")));
            return None;
        }
        if decl.generics.is_some() && !self.core {
            self.err(IrError::unsupported(decl.span, "generic parameters"));
            return None;
        }
        let sig: Vec<(String, bool)> =
            decl.params.iter().flatten().map(|p| (p.name.name.clone(), p.default.is_some())).collect();
        let r = match kind.as_str() {
            "type" => self.declare_type(info),
            "const" => self.declare_const(info),
            "state" => self.declare_state(info),
            "fn" => self.declare_fn(info),
            "rule" => self.declare_rule(info),
            "test" => self.declare_test(info),
            "law" => self.declare_law(info),
            "app" => self.declare_app(info),
            "task" | "event" | "flow" | "note" | "kind" | "handler" => {
                self.err(no_kind(decl));
                return None;
            }
            _ => {
                self.err(IrError::error(
                    "E-KIND-UNKNOWN",
                    decl.kind.span,
                    format!("`{kind}` is neither a core kind nor a kind of a used library"),
                ));
                return None;
            }
        };
        let callee = match r {
            DeclRef::Fn(f) => Some(crate::expr::Callee::Fn(f)),
            DeclRef::Rule(x) => Some(crate::expr::Callee::Rule(x)),
            DeclRef::Type(t) if decl.params.is_some() => Some(crate::expr::Callee::Record(t)),
            _ => None,
        };
        if let Some(c) = callee {
            self.sigs.insert(c, sig);
        }
        Some(r)
    }

    pub(crate) fn decl_module(&self, d: DeclRef) -> ModuleId {
        self.prog.info(d).module
    }

    fn qualified_name(&self, d: DeclRef) -> String {
        self.prog.qualified(self.prog.info(d))
    }

    /// Pass 5: types of fields, parameters, states and results, and defaults.
    pub(super) fn lower_signature(&mut self, d: DeclRef, decl: &ast::Decl) {
        let r = self.generics_of(decl).and_then(|generics| {
            self.generics = generics;
            self.signature(d, decl)
        });
        self.generics.clear();
        if let Err(e) = r {
            let name = self.qualified_name(d);
            self.err(e.in_decl(&name));
        }
    }

    fn signature(&mut self, d: DeclRef, decl: &ast::Decl) -> R<()> {
        let m = self.decl_module(d);
        match d {
            DeclRef::Type(t) => self.type_signature(t, m, decl),
            DeclRef::State(s) => self.state_signature(s, m, decl),
            DeclRef::Const(c) => self.const_signature(c, m, decl),
            DeclRef::Fn(f) => self.fn_signature(f, m, decl),
            DeclRef::Rule(r) => self.rule_signature(r, m, decl),
            DeclRef::Test(t) => self.test_signature(t, m, decl),
            DeclRef::Law(l) => self.law_signature(l, m, decl),
            DeclRef::App(a) => self.app_signature(a, m, decl),
            DeclRef::Event(_)
            | DeclRef::Flow(_)
            | DeclRef::Handler(_)
            | DeclRef::Pretend(_)
            | DeclRef::Note(_)
            | DeclRef::Kind(_)
            | DeclRef::Device(_) => Err(no_kind(decl)),
        }
    }

    /// Pass 6: notes and bodies.
    pub(super) fn lower_decl_body(&mut self, d: DeclRef, decl: &ast::Decl) {
        let r = self.generics_of(decl).and_then(|generics| {
            self.generics = generics;
            self.decl_body(d, decl)
        });
        self.generics.clear();
        if let Err(e) = r {
            let name = self.qualified_name(d);
            self.err(e.in_decl(&name));
        }
    }

    fn decl_body(&mut self, d: DeclRef, decl: &ast::Decl) -> R<()> {
        let m = self.decl_module(d);
        self.check_notes(m, &decl.kind.dotted(), &decl.notes)?;
        match d {
            DeclRef::Type(_) => Ok(()),
            DeclRef::State(s) => self.state_body(s, m, decl),
            DeclRef::Const(c) => self.const_body(c, m, decl),
            DeclRef::Fn(f) => self.fn_body(f, m, decl),
            DeclRef::Rule(r) => self.rule_body(r, m, decl),
            DeclRef::Test(t) => self.test_body(t, m, decl),
            DeclRef::Law(l) => self.law_body(l, m, decl),
            DeclRef::App(a) => self.app_notes(a, decl),
            DeclRef::Event(_)
            | DeclRef::Flow(_)
            | DeclRef::Handler(_)
            | DeclRef::Pretend(_)
            | DeclRef::Note(_)
            | DeclRef::Kind(_)
            | DeclRef::Device(_) => Err(no_kind(decl)),
        }
    }
}

/// A kind of the language that is not built.
fn no_kind(decl: &ast::Decl) -> IrError {
    IrError::unsupported(decl.kind.span, format!("kind `{}`", decl.kind.dotted()))
}
