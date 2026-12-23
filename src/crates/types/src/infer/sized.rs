//! A literal where a type is written that it is not of: a run that comes to it could only stop, so it is said before one.
//!
//! The literal itself stands there: an argument, a field, a `let` with its type, a write, a body that is one expression.
//! What an `if` gives, or a `return` in a block, the run finds. So it is of a number outside its range.

use super::Body;
use crate::text::written;
use spec_lang_diag::Diag;
use spec_lang_ir::shape::open;
use spec_lang_ir::{Expr, ExprKind, Lit, Patterned, Place, PlaceRoot, PlaceStep, Program, Ty, TypeDef};

impl<'p> Body<'_, 'p> {
    /// `x` stands where `ty` is written.
    pub(super) fn fits(&mut self, x: &'p Expr, ty: &Ty) {
        if let ExprKind::Text(text) = &x.kind
            && let Some(Patterned::Texts(fitting)) = self.p.fitting(ty)
            && !fitting.table.matches(text)
        {
            let what = format!("a text that is no `{}`: its pattern does not take it", written(self.p, ty));
            self.wrong(Diag::error("E-CLAIM", x.span, what));
            return;
        }
        let (size, what) = match &x.kind {
            ExprKind::Text(text) => (text.chars().count() as i128, "a text"),
            ExprKind::Lit(Lit::Bytes(bytes)) => (bytes.len() as i128, "bytes"),
            _ => return,
        };
        let (ty, _) = open(self.p, ty);
        let Ty::Len(_, lo, hi) = &*ty else { return };
        if lo.known().is_none_or(|lo| lo <= size) && hi.known().is_none_or(|hi| size <= hi) {
            return;
        }
        let what = format!("{what} of the size {size} where the type is `{}`", written(self.p, &ty));
        self.wrong(Diag::error("E-CLAIM", x.span, what));
    }

    /// `x` is written to `place`.
    pub(super) fn fits_at(&mut self, x: &'p Expr, place: &'p Place) {
        let root = match &place.root {
            PlaceRoot::State(s) => Some(&self.p.state(*s).ty),
            PlaceRoot::Local { name, .. } => self.locals.iter().rev().find(|l| l.name == *name).and_then(|l| l.written),
            PlaceRoot::Device(_) => None,
        };
        let p = self.p;
        if let Some(ty) = place.path.iter().try_fold(root, |ty, step| Some(inside(p, ty?, step))).flatten() {
            self.fits(x, ty);
        }
    }
}

/// The type that is written of what a step leads to.
fn inside<'p>(p: &'p Program, ty: &'p Ty, step: &PlaceStep) -> Option<&'p Ty> {
    let ty = under(p, ty);
    match step {
        PlaceStep::Index(_) => ty.item(),
        PlaceStep::Field(name) => {
            let Ty::Named(t, args) = ty else { return None };
            let TypeDef::Record(fields) = &p.ty(*t).def else { return None };
            fields.iter().find(|f| f.name == *name && args.is_empty()).map(|f| &f.ty)
        }
    }
}

/// `ty` without its claims and without the aliases that take no arguments.
fn under<'p>(p: &'p Program, ty: &'p Ty) -> &'p Ty {
    match ty {
        Ty::Where(of, _) => under(p, of),
        Ty::Named(t, args) if args.is_empty() => match &p.ty(*t).def {
            TypeDef::Alias(of) => under(p, of),
            _ => ty,
        },
        _ => ty,
    }
}
