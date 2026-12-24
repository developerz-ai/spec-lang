//! `Atomic[T]`: a place with a type of its own. The program never says where a plain value becomes one, nor, in a law or a
//! test, where one is read; here `atomic.new` and `atomic.value` say it.

use super::code::is_quiet;
use super::{Code, R};
use crate::node::*;
use crate::prim::Prim;
use crate::ty::LTy;
use spec_lang_ir as ir;
use spec_lang_ir::{AtomicOp, ExprKind as K};
use spec_lang_syntax::Span;

/// `value` as a place of the type `want` takes it.
pub(super) fn held(want: &LTy, value: Expr) -> Expr {
    if !matches!(want, LTy::Atomic(_)) || matches!(value.ty, LTy::Atomic(_) | LTy::Never) {
        return value;
    }
    let span = value.span;
    Expr::prim(Prim::AtomicNew, vec![value], want.clone(), span)
}

/// What `e` holds, where it is an atomic place.
pub(super) fn value(e: Expr) -> Expr {
    let LTy::Atomic(of) = &e.ty else { return e };
    let (of, span) = ((**of).clone(), e.span);
    Expr::prim(Prim::AtomicValue, vec![e], of, span)
}

impl<'p> Code<'_, 'p> {
    /// `e`, typed as what its atomic place holds, as a read of that place.
    pub(super) fn looked(&mut self, e: Expr) -> Expr {
        if matches!(e.ty, LTy::Atomic(_)) {
            return value(e);
        }
        let prog = self.low.prog;
        let ty = match &e.kind {
            ExprKind::State(s) | ExprKind::WorldState { state: s, .. } => {
                prog.states.get(s.index()).map(|s| self.low.erase(&s.ty))
            }
            ExprKind::Field { ty, index, .. } => match &prog.ty(self.low.declared(*ty).0).def {
                ir::TypeDef::Record(fields) => fields.get(*index as usize).map(|f| self.low.field(*ty, &f.ty)),
                _ => None,
            },
            // Of one type in every variant that has it.
            ExprKind::VariantField { ty, name, .. } => match &prog.ty(self.low.declared(*ty).0).def {
                ir::TypeDef::Sum(variants) => {
                    let field = variants.iter().flat_map(|v| &v.fields).find(|f| f.name.as_str() == name);
                    field.map(|f| self.low.field(*ty, &f.ty))
                }
                _ => None,
            },
            _ => None,
        };
        match ty {
            Some(ty @ LTy::Atomic(_)) => value(Expr { ty, ..e }),
            _ => e,
        }
    }

    /// `p.load(o)`, `p.store(x, o)`, `p.replace_if(old, new, o)`, `p.fetch_add(n, o)`: what it gives. A change of the
    /// place goes to `out`; what was there before is kept where somebody `asks` for it. Its arguments and keys are
    /// names and literals, unless nobody can tell when they run.
    pub(super) fn atomic(&mut self, e: &'p ir::Expr, asks: bool, out: &mut Vec<Stmt>) -> R<Expr> {
        let span = e.span;
        let K::Atomic { place: at, op, args, order } = &e.kind else {
            return Err(self.unsupported(span, e.kind.form()));
        };
        let order = Expr::new(ExprKind::Text(order.word().into()), LTy::Text, span);
        let mut place = self.place(at)?;
        let LTy::Atomic(of) = place.ty.clone() else {
            return Err(self.unsupported(span, "an atomic operation on a place that is no `Atomic`"));
        };
        let op = match op {
            AtomicOp::Load => {
                let at = self.read(&place, span)?;
                return Ok(Expr::prim(Prim::AtomicLoad, vec![at, order], *of, span));
            }
            AtomicOp::Store => Prim::AtomicStore,
            AtomicOp::ReplaceIf => Prim::AtomicReplaceIf,
            AtomicOp::FetchAdd => Prim::AtomicAdd,
        };
        // No claim reads an atomic place, so what one says of a value around it stays as it is.
        place.around.clear();
        // The keys run before the arguments; a change in place has it the other way round.
        for step in &mut place.path {
            if let PlaceStep::MapKey(k) | PlaceStep::ListIndex(k) | PlaceStep::ArrayIndex(k) = step {
                *k = self.hold("key", k.clone(), out);
            }
        }
        let (is_told, mut given) = (args.iter().all(is_quiet), self.exprs(args)?);
        if !is_told {
            given = given.into_iter().map(|x| self.hold("argument", x, out)).collect();
        }
        if let (Prim::AtomicAdd, LTy::Word(w)) = (op, &*of) {
            given.push(Expr::new(ExprKind::Int(w.bits().into()), LTy::Int, span));
            given.push(Expr::new(ExprKind::Bool(w.signed()), LTy::Bool, span));
        }
        given.push(order);
        let mut gives = Expr::new(ExprKind::Unit, LTy::Unit, span);
        let mut was = None;
        if asks && op == Prim::AtomicAdd {
            let (name, read) = (self.name("was"), value(self.read(&place, span)?));
            self.bind(&name, (*of).clone());
            gives = Expr::new(ExprKind::Local(name.clone()), *of, span);
            was = Some(Box::new(Was { name, read }));
        }
        let kind = self.ask_write(at, false, StmtKind::Mutate { place, op, args: given, was }, out);
        out.push(Stmt::new(kind, span));
        Ok(gives)
    }

    /// The same as one expression.
    pub(super) fn atomic_expr(&mut self, e: &'p ir::Expr) -> R<Expr> {
        let (mark, mut stmts) = (self.mark(), Vec::new());
        let gives = self.atomic(e, true, &mut stmts);
        self.reset(mark);
        gives.map(|gives| if stmts.is_empty() { gives } else { giving(stmts, gives, e.span) })
    }
}

/// `stmts`, and behind them `gives`, as one expression.
pub(super) fn giving(mut stmts: Vec<Stmt>, gives: Expr, span: Span) -> Expr {
    let ty = gives.ty.clone();
    if ty != LTy::Unit {
        stmts.push(Stmt::new(StmtKind::Return(Some(gives)), span));
    }
    Expr::new(ExprKind::Block(Block { stmts, ty: ty.clone(), span }), ty, span)
}
