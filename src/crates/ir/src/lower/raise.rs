//! Where the program raises an error, which `raised(this)` of a template asks: the default status of an `error` depends
//! on it. Found in the text, for a constant can ask before the body that raises it is lowered.

use super::{Entry, Lowerer};
use crate::expr::{Expr, ExprKind};
use crate::ids::*;
use crate::lower::note::clauses;
use crate::lower::scope::Binding;
use crate::lower::walk;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, Body, ExprKind as AK, Tail};
use std::collections::BTreeSet;

/// One place that raises an error of the program.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Raise {
    pub(crate) error: TypeId,
    /// `guard` or `fail`; `access` once a program may write that note.
    pub(crate) site: &'static str,
}

impl Lowerer {
    /// Every place in a rule, a task or a function that raises an error which is declared. A test raises none: it says
    /// which one it expects.
    pub(super) fn raises_of(&self, entries: &[Entry<'_>]) -> Vec<Raise> {
        let mut out = Vec::new();
        for e in entries.iter().filter(|e| matches!(e.d, DeclRef::Rule(_) | DeclRef::Fn(_))) {
            let m = self.decl_module(e.d);
            let mut raised = |word: &ast::Expr, site| {
                let word = if let AK::Call(callee, _) = &word.kind { callee } else { word };
                let named = word.as_name().map(|name| self.lookup(m, name, word.span));
                if let Some(Ok(Binding::Decl(DeclRef::Type(error)))) = named {
                    out.push(Raise { error, site });
                }
            };
            for (note, site) in [("guard", "guard"), ("access", "access")] {
                for clause in clauses(&e.decl.notes, note) {
                    if let AK::Else(_, error) = &clause.kind {
                        raised(error, site);
                    }
                }
            }
            if let Tail::Body(Body::Value(v)) = &e.decl.tail {
                walk::value(v, &mut |e| {
                    if let AK::Fail(error) = &e.kind {
                        raised(error, "fail");
                    }
                });
            }
        }
        out
    }

    /// `raised(this)`: the places that raise `error`, as the set they are.
    pub(crate) fn raised(&self, error: TypeId, span: Span) -> Expr {
        let sites: BTreeSet<&str> = self.raises.iter().filter(|r| r.error == error).map(|r| r.site).collect();
        let text = |site: &str| Expr::new(ExprKind::Text(site.to_string()), span);
        Expr::new(ExprKind::SetOf(sites.into_iter().map(text).collect()), span)
    }
}
