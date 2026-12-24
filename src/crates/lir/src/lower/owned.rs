//! Values that somebody owns. The checker has shown that each ends once, so nothing of that is left here but what a law
//! asks for, `s.live(T)`: a state for each owned type, its ledger, in which a `return` of `own T` enters its value and
//! what ends one takes it out.

use super::{Code, Lowerer, R, id32};
use crate::node::*;
use crate::prim::Prim;
use crate::program::{State, StateRole, kinds};
use crate::ty::{DTy, LTy};
use spec_lang_ir as ir;
use spec_lang_ir::visit::{exprs_of, walk_expr};
use spec_lang_ir::{ExprKind as K, Mode, Program, StateId, Ty, TypeId};
use spec_lang_syntax::Span;
use std::collections::BTreeSet;

/// Every type of which a value is owned, or a law asks which are, ascending. Each has a name and no arguments.
pub(super) fn types(prog: &Program) -> Vec<TypeId> {
    let mut out = BTreeSet::new();
    for r in &prog.rules {
        let given = r.params.iter().filter(|x| x.mode == Mode::Own).map(|x| &x.ty);
        let types = given.chain(r.result.as_ref().filter(|_| r.result_own));
        out.extend(types.filter_map(|t| if let Ty::Named(t, _) = t { Some(*t) } else { None }));
    }
    for d in prog.own() {
        for e in exprs_of(prog, d) {
            walk_expr(prog, e, &mut |x| {
                if let K::LiveValues { ty, .. } = x.kind {
                    out.insert(ty);
                }
            });
        }
    }
    out.into_iter().collect()
}

impl Lowerer<'_> {
    /// The ledger of `ty`. They stand behind the states of the program, in the order of their types.
    pub(super) fn ledger(&self, ty: TypeId) -> Option<StateId> {
        let i = self.owned.iter().position(|t| *t == ty)?;
        Some(StateId(id32(self.prog.states.len() + i)))
    }

    /// Empty where a program begins, as nobody owns anything yet. What stands in one was checked where it was given, so
    /// a write to it asks nothing.
    pub(super) fn ledgers(&mut self) -> Vec<State> {
        let prog = self.prog;
        let mut taken: BTreeSet<(ir::ModuleId, String)> =
            prog.states.iter().map(|s| (s.info.module, s.info.name.clone())).collect();
        let mut out = Vec::new();
        for of in self.owned.clone() {
            let decl = &prog.ty(of).info;
            let mut info = self.info(decl);
            info.name = format!("live_{}", crate::names::snake(&info.name));
            while !taken.insert((info.module, info.name.clone())) {
                info.name.push('_');
            }
            // As a report calls it. No declaration has a name like this.
            info.qualified = format!("live({})", info.qualified);
            let named = Ty::Named(of, Vec::new());
            info.labels = kinds(prog.labels_of(&[], &named));
            let ty = LTy::list(self.erase(&named));
            let check = DTy::Unchecked(Box::new(ty.clone()));
            out.push(State { info, ty, check, init: None, role: StateRole::Ledger(of), level: None });
        }
        out
    }
}

impl<'p> Code<'_, 'p> {
    /// The ledger of `ty`, read, and as a place.
    fn ledger(&mut self, ty: TypeId, span: Span) -> R<(Expr, Place)> {
        let state = self.low.ledger(ty).ok_or_else(|| self.unsupported(span, "a type of which nobody owns a value"))?;
        let of = LTy::list(self.low.erase(&Ty::Named(ty, Vec::new())));
        let root = PlaceRoot::State(state);
        let place = Place {
            root,
            path: Vec::new(),
            ty: of.clone(),
            check: None,
            trusted: false,
            key: None,
            around: Vec::new(),
        };
        Ok((Expr::new(ExprKind::State(state), of, span), place))
    }

    /// `value`, which is owned from here on: another entry of the ledger, also beside an equal one.
    pub(super) fn mint(&mut self, ty: TypeId, value: &'p ir::Expr, span: Span) -> R<Expr> {
        let value = self.expr(value)?;
        if value.ty == LTy::Never {
            return Ok(value);
        }
        let (all, place) = self.ledger(ty, span)?;
        let (mark, mut stmts) = (self.mark(), Vec::new());
        let owned = self.hold("owned", value, &mut stmts);
        self.reset(mark);
        let list = all.ty.clone();
        let one = Expr::new(ExprKind::List(vec![owned.clone()]), list.clone(), span);
        let more = Expr::prim(Prim::ListConcat, vec![all, one], list.clone(), span);
        let ascending = Expr::new(ExprKind::Bool(false), LTy::Bool, span);
        let value = Expr::prim(Prim::ListSort, vec![more, ascending], list, span);
        stmts.push(Stmt::new(StmtKind::Assign { place, value }, span));
        Ok(gives(owned, stmts))
    }

    /// The local `name`, whose value has no owner from here on: one entry fewer in the ledger. The checker lets nothing
    /// end that is not there; were there none, the run stops, and no `else` handles that.
    pub(super) fn end(&mut self, name: &str, ty: TypeId, span: Span) -> R<Expr> {
        let name = self.stand_in(name).to_string();
        let of = self.local(&name, span)?;
        let owned = Expr::new(ExprKind::Local(name.clone()), of.clone(), span);
        let (all, place) = self.ledger(ty, span)?;
        let one = self.name("one");
        let same = vec![Expr::new(ExprKind::Local(one.clone()), of.clone(), span), owned.clone()];
        let is_it = ExprKind::Lambda(Box::new(Lambda {
            params: vec![(one, of.clone())],
            captures: vec![(name, of.clone())],
            result: LTy::Bool,
            body: LambdaBody::Expr(Expr::prim(Prim::Eq, same, LTy::Bool, span)),
        }));
        let is_it = Expr::new(is_it, LTy::func(vec![of], LTy::Bool), span);
        let found = Expr::prim(Prim::ListPosition, vec![all, is_it], LTy::option(LTy::Int), span);
        let nowhere = Expr::new(ExprKind::Int(-1), LTy::Int, span);
        let found = ExprKind::Else { value: Box::new(found), fallback: Box::new(nowhere), unwrap: true };
        let at = self.name("at");
        let held = StmtKind::Let {
            name: at.clone(),
            mutable: false,
            ty: LTy::Int,
            check: Some(DTy::Range { lo: 0, hi: i128::MAX, inclusive: true }),
            value: Expr::new(found, LTy::Int, span),
        };
        let at = Expr::new(ExprKind::Local(at), LTy::Int, span);
        let taken = StmtKind::Mutate { place, op: Prim::ListRemove, args: vec![at], was: None };
        Ok(gives(owned, vec![Stmt::new(held, span), Stmt::new(taken, span)]))
    }

    /// `s.live(T)`: the ledger of a world.
    pub(super) fn live(&mut self, world: &'p ir::Expr, ty: TypeId, span: Span) -> R<Expr> {
        let recv = self.boxed(world)?;
        let (all, _) = self.ledger(ty, span)?;
        let ExprKind::State(state) = all.kind else { return Ok(all) };
        Ok(Expr::new(ExprKind::WorldState { recv, state }, all.ty, span))
    }
}

/// `value` behind `stmts`.
pub(super) fn gives(value: Expr, mut stmts: Vec<Stmt>) -> Expr {
    let (ty, span) = (value.ty.clone(), value.span);
    stmts.push(Stmt::new(StmtKind::Return(Some(value)), span));
    Expr::new(ExprKind::Block(Block { stmts, ty: ty.clone(), span }), ty, span)
}
