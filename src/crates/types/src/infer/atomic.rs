//! `Atomic[T]`: what a machine reads and writes in one step, with an order that the access names. No expression is of it
//! but the place in front of `load`, `store`, `replace_if` and `fetch_add`: a law and a test, beside which nobody else
//! runs, read a plain `T`, and nobody else reads it as it is.

use super::Body;
use crate::ty::Type;
use spec_lang_diag::Diag;
use spec_lang_ir::{Expr, ExprKind, Program, Ty, TypeDef, TypeId};
use std::collections::BTreeSet;

/// The declared types of `p` that hold an `Atomic`, at any depth.
pub(super) fn holders(p: &Program) -> BTreeSet<TypeId> {
    let mut out = BTreeSet::new();
    let types = || (0..).map(TypeId).zip(&p.types);
    let parts = |def: &TypeDef| -> Vec<Ty> {
        match def {
            TypeDef::Record(fields) => fields.iter().map(|f| f.ty.clone()).collect(),
            TypeDef::Sum(variants) => variants.iter().flat_map(|v| &v.fields).map(|f| f.ty.clone()).collect(),
            TypeDef::Alias(of) => vec![of.clone()],
            TypeDef::Rules(_) => Vec::new(),
        }
    };
    loop {
        let more = types().filter(|(t, d)| !out.contains(t) && parts(&d.def).iter().any(|t| holds(t, &out)));
        let more: Vec<TypeId> = more.map(|(t, _)| t).collect();
        if more.is_empty() {
            return out;
        }
        out.extend(more);
    }
}

fn holds(t: &Ty, known: &BTreeSet<TypeId>) -> bool {
    let is = match t {
        Ty::Atomic(_) => true,
        Ty::Named(t, _) => known.contains(t),
        _ => false,
    };
    is || t.inside().into_iter().any(|t| holds(t, known))
}

impl<'p> Body<'_, 'p> {
    /// The type of what stands before a dot or an index: a place, which nobody reads yet.
    pub(super) fn before(&mut self, e: &'p Expr) -> Type {
        let t = self.of(e, None);
        self.it.set(e, &t);
        t
    }

    /// What an expression of type `t` is where its value is read.
    pub(super) fn read(&mut self, e: &Expr, t: Type) -> Type {
        if matches!(e.kind, ExprKind::Borrow { .. }) {
            return t;
        }
        match self.it.solver.shallow(&t) {
            Type::Atomic(inner) if self.undisturbed => (**inner).clone(),
            Type::Atomic(_) => {
                let what =
                    "another core may change this while it is read: a `machine` body says in which order it reads";
                let read = format!("{}.load(acquire)", self.p.snippet(e.span));
                self.wrong(Diag::error("E-ALTITUDE", e.span, what).with_expected(read, self.p.snippet(e.span)))
            }
            Type::Named(ty, _) if !self.undisturbed && self.it.atomic.contains(ty) && is_place(e) => {
                let what = format!("a copy of a {} is not taken in one step", self.text(&t));
                let note = "lend the place: `ref p` to read it, `mut p` to change it";
                self.wrong(Diag::error("E-ALTITUDE", e.span, what).with_note(note))
            }
            _ => t,
        }
    }

    /// What a place of type `want` takes: an `Atomic[T]` starts as a `T`.
    pub(super) fn wants<'t>(&self, e: &Expr, want: &'t Type) -> &'t Type {
        match (want, &e.kind) {
            (_, ExprKind::Borrow { .. }) => want,
            (Type::Atomic(inner), _) => inner,
            _ => want,
        }
    }
}

fn is_place(e: &Expr) -> bool {
    matches!(e.kind, ExprKind::State(_) | ExprKind::Local(_) | ExprKind::Prop { .. } | ExprKind::Index { .. })
}
