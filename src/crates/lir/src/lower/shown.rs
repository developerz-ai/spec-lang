//! The text of `all(a: f(x), b: g(y))`. The LIR has a tuple for it, whose parts have no names, so the names stand in the
//! text that is made here.

use super::owned::gives;
use super::{Code, R, id32};
use crate::node::*;
use crate::prim::Prim;
use crate::ty::LTy;
use spec_lang_ir as ir;
use spec_lang_types::Type;

impl<'p> Code<'_, 'p> {
    /// The value of `x` in an interpolated text.
    pub(super) fn shown(&mut self, x: &'p ir::Expr) -> R<Part> {
        let ty = self.low.typed.ty(x).cloned();
        let value = self.expr(x)?;
        Ok(Part::Show(match ty {
            Some(ty) if ty.names_parts() => self
                .text_of_parts(value, &ty)
                .ok_or_else(|| self.unsupported(x.span, "the text of a value that holds an `all(..)`"))?,
            _ => value,
        }))
    }

    /// The text of `value`, an `all(..)`; `None` where it is in something else.
    fn text_of_parts(&mut self, value: Expr, ty: &Type) -> Option<Expr> {
        let (Type::Group(parts), LTy::Tuple(types)) = (ty, value.ty.clone()) else { return None };
        let span = value.span;
        let name = self.name("all");
        let all = Expr::new(ExprKind::Local(name.clone()), value.ty.clone(), span);
        let mut text = Vec::new();
        for (i, ((name, ty), part)) in parts.iter().zip(types).enumerate() {
            text.push(Part::Lit(format!("{}{name}: ", if i == 0 { "all(" } else { ", " })));
            let path = vec![PathStep::TupleItem(id32(i))];
            let part = Expr::new(ExprKind::Project { value: Box::new(all.clone()), path }, part, span);
            text.push(Part::Show(if ty.names_parts() { self.text_of_parts(part, ty)? } else { self.quoted(part) }));
        }
        text.push(Part::Lit(")".into()));
        let held = StmtKind::Let { name, mutable: false, ty: value.ty.clone(), check: None, value };
        Some(gives(Expr::new(ExprKind::Interp(text), LTy::Text, span), vec![Stmt::new(held, span)]))
    }

    /// `x` as it is shown in another value: a text has its quotes there, and is shown in a list for them, whose brackets go.
    fn quoted(&mut self, x: Expr) -> Expr {
        if !matches!(x.ty, LTy::Text | LTy::Url | LTy::Token | LTy::Date) {
            return x;
        }
        let span = x.span;
        let list = LTy::list(x.ty.clone());
        let list = Expr::new(ExprKind::List(vec![x]), list, span);
        let name = self.name("shown");
        let shown = Expr::new(ExprKind::Interp(vec![Part::Show(list)]), LTy::Text, span);
        let held = StmtKind::Let { name: name.clone(), mutable: false, ty: LTy::Text, check: None, value: shown };
        let int = |n| Expr::new(ExprKind::Int(n), LTy::Int, span);
        let text = || Expr::new(ExprKind::Local(name.clone()), LTy::Text, span);
        let size = Expr::prim(Prim::TextSize, vec![text()], LTy::Int, span);
        let size = Expr::prim(Prim::IntSub, vec![size, int(2)], LTy::Int, span);
        let rest = Expr::prim(Prim::TextDrop, vec![text(), int(1)], LTy::Text, span);
        let inside = Expr::prim(Prim::TextTake, vec![rest, size], LTy::Text, span);
        gives(inside, vec![Stmt::new(held, span)])
    }
}
