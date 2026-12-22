//! Statements, blocks and places.

use super::{R, Typer, id32};
use crate::node::*;
use crate::prim::Prim;
use crate::ty::{ClaimId, LTy};
use spec_lang_diag::Diag;
use spec_lang_ir as ir;
use spec_lang_ir::{MutOp, StmtKind as S, Ty, within};
use std::borrow::Cow;

/// Whether running the statements can reach their end without `return` or a failure.
fn falls_through(stmts: &[Stmt]) -> bool {
    match stmts.last().map(|s| &s.kind) {
        Some(StmtKind::Return(_)) => false,
        Some(StmtKind::If { then, els: Some(els), .. }) => falls_through(&then.stmts) || falls_through(&els.stmts),
        Some(StmtKind::Match { arms, .. }) => arms.iter().any(|a| falls_through(&a.body.stmts)),
        Some(StmtKind::Expr(e)) => e.ty != LTy::Never,
        // A loop may run no body, and any other goes on.
        _ => true,
    }
}

impl<'p> Typer<'_, 'p> {
    /// A block whose `return` is its value (a body, a lambda, a block expression).
    pub(crate) fn value_block(&mut self, b: &'p ir::Block) -> R<Block> {
        let ret = self.fresh();
        self.returns.push(ret.clone());
        let stmts = self.stmts(&b.stmts);
        self.returns.pop();
        let stmts = stmts?;
        if falls_through(&stmts) {
            match self.shallow(&ret) {
                LTy::Var(_) | LTy::Unit => self.unify(&ret, &LTy::Unit, b.span)?,
                // The engine gives `()` here; the conform of a declared result reports it.
                _ => {}
            }
        } else if let LTy::Var(_) = self.shallow(&ret) {
            self.solve(&ret, LTy::Never);
        }
        Ok(Block { stmts, ty: ret, span: b.span })
    }

    /// A block inside statements: a `return` leaves the enclosing value block.
    pub(crate) fn block(&mut self, b: &'p ir::Block) -> R<Block> {
        let ty = self.returns.last().cloned().unwrap_or(LTy::Unit);
        Ok(Block { stmts: self.stmts(&b.stmts)?, ty, span: b.span })
    }

    pub(crate) fn stmts(&mut self, stmts: &'p [ir::Stmt]) -> R<Vec<Stmt>> {
        let mark = self.mark();
        let out: R<Vec<Stmt>> = stmts.iter().map(|s| self.stmt(s)).collect();
        self.reset(mark);
        out
    }

    pub(crate) fn stmt(&mut self, s: &'p ir::Stmt) -> R<Stmt> {
        let span = s.span;
        let kind = match &s.kind {
            S::Let { name, mutable, ty, value } => {
                let v = self.expr(value)?;
                let check = match ty {
                    Some(t) => {
                        let want = self.low.erase(t);
                        self.unify(&v.ty, &want, span)?;
                        Some(self.low.dty(t))
                    }
                    None => None,
                };
                let lty = v.ty.clone();
                self.bind(name, lty.clone());
                StmtKind::Let { name: name.clone(), mutable: *mutable, ty: lty, check, value: v }
            }
            S::Assign { place, value } => {
                let v = self.expr(value)?;
                let p = self.place(place)?;
                self.unify(&v.ty, &p.ty, span)?;
                StmtKind::Assign { place: p, value: v }
            }
            S::Mutate { place, op, args } => {
                let args = self.exprs(args)?;
                let p = self.place(place)?;
                let op = self.mut_prim(&p.ty, *op, &args, span)?;
                StmtKind::Mutate { place: p, op, args }
            }
            S::MemberCall { .. } | S::Match { .. } => return Err(self.unsupported(span, s.kind.form())),
            S::Expr(e) => StmtKind::Expr(self.expr(e)?),
            S::Return(v) => {
                let ret = self.returns.last().cloned().unwrap_or(LTy::Unit);
                let v = match v {
                    Some(e) => Some(self.expr(e)?),
                    None => None,
                };
                let ty = v.as_ref().map_or(LTy::Unit, |e| e.ty.clone());
                self.unify(&ret, &ty, span)?;
                StmtKind::Return(v)
            }
            S::Assert(e) => StmtKind::Assert(self.expr_as(e, &LTy::Bool)?),
            S::For { var, iter, body } => {
                let it = self.expr(iter)?;
                let (iter, item) = match self.shallow(&it.ty) {
                    LTy::List(t) => (it, *t),
                    LTy::Set(t) => (self.prim(Prim::SetList, vec![it], LTy::List(t.clone()), iter.span), *t),
                    LTy::Range(of) if *of == LTy::Int => {
                        (self.prim(Prim::RangeList, vec![it], LTy::list(LTy::Int), iter.span), LTy::Int)
                    }
                    other => {
                        return Err(Diag::error(
                            "E-TYPE-MISMATCH",
                            iter.span,
                            format!("`for` needs a List, Set or range, found {}", self.low.show_ty(&self.zonk(&other))),
                        )
                        .with_decl(self.decl.clone()));
                    }
                };
                let mark = self.mark();
                self.bind(var, item.clone());
                let body = self.block(body);
                self.reset(mark);
                StmtKind::For { var: var.clone(), ty: item, iter, body: body? }
            }
            S::While { cond, body } => {
                let cond = self.expr_as(cond, &LTy::Bool)?;
                StmtKind::While { cond, body: self.block(body)? }
            }
            S::If { cond, then, els } => {
                let cond = self.expr_as(cond, &LTy::Bool)?;
                let then = self.block(then)?;
                let els = match els {
                    Some(b) => Some(self.block(b)?),
                    None => None,
                };
                StmtKind::If { cond, then, els }
            }
            S::Expect { subject, expect } => {
                let subject = self.expr(subject)?;
                let expect = self.expected(expect, &subject.ty)?;
                StmtKind::Expect { subject, expect }
            }
        };
        Ok(Stmt::new(kind, span))
    }

    pub(crate) fn expected(&mut self, e: &'p ir::Expect, ty: &LTy) -> R<Expected> {
        Ok(match e {
            ir::Expect::Value(x) => Expected::Value(self.expr_as(x, ty)?),
            ir::Expect::Fail(f) => Expected::Fail { name: f.error.name.clone(), args: self.failure(f)? },
        })
    }

    fn mut_prim(&mut self, ty: &LTy, op: MutOp, args: &[Expr], span: spec_lang_syntax::Span) -> R<Prim> {
        let fit = |me: &mut Self, want: &[LTy]| -> R<()> {
            if want.len() != args.len() {
                return Err(Diag::error("E-TYPE-ARITY", span, format!("`{op:?}` takes {} argument(s)", want.len()))
                    .with_decl(me.decl.clone()));
            }
            for (a, w) in args.iter().zip(want) {
                me.unify(&a.ty, w, a.span)?;
            }
            Ok(())
        };
        match (self.shallow(ty), op) {
            (LTy::List(t), MutOp::Push) => fit(self, &[*t]).map(|_| Prim::ListPush),
            (LTy::List(t), MutOp::Insert) => fit(self, &[LTy::Int, *t]).map(|_| Prim::ListInsert),
            (LTy::List(_), MutOp::Remove) => fit(self, &[LTy::Int]).map(|_| Prim::ListRemove),
            (LTy::Set(t), MutOp::Insert) => fit(self, &[*t]).map(|_| Prim::SetInsert),
            (LTy::Set(t), MutOp::Remove) => fit(self, &[*t]).map(|_| Prim::SetRemove),
            (LTy::Map(k, _), MutOp::Remove) => fit(self, &[*k]).map(|_| Prim::MapRemove),
            (other, op) => Err(Diag::error(
                "E-TYPE-MISMATCH",
                span,
                format!("`{op:?}` does not apply to {}", self.low.show_ty(&self.zonk(&other))),
            )
            .with_decl(self.decl.clone())),
        }
    }

    /// The place a statement writes, with every declared type and claim on
    /// the way to it. A record's field has the field's type wherever the
    /// record is; the root has the one its `state` or `var` writes.
    fn place(&mut self, p: &'p ir::Place) -> R<Place> {
        let prog = self.low.prog;
        let (root, mut ty, mut decl): (PlaceRoot, LTy, Option<Cow<'p, Ty>>) = match &p.root {
            ir::PlaceRoot::State(s) => {
                let st = &prog.state(*s).ty;
                (PlaceRoot::State(*s), self.low.erase(st), Some(st.into()))
            }
            ir::PlaceRoot::Local { name, ty: written } => match self.local(name) {
                Some(t) => (PlaceRoot::Local(name.clone()), t, written.as_ref().map(Cow::from)),
                None => return Err(self.unsupported(p.span, format!("`{name}` has no value here"))),
            },
            ir::PlaceRoot::Device(_) => return Err(self.unsupported(p.span, p.root.form())),
        };
        let mut path = Vec::new();
        let mut key = None;
        let mut around: Vec<Vec<(u32, ClaimId)>> = Vec::new();
        for (depth, step) in p.path.iter().enumerate() {
            let (inner, claims) = decl.map_or((None, Vec::new()), |d| {
                let (inner, claims) = self.low.open(d);
                (Some(inner), claims)
            });
            around.push(claims.into_iter().map(|c| (id32(depth), c)).collect());
            key = None;
            match step {
                ir::PlaceStep::Field(f) => {
                    let LTy::Named(t) = self.shallow(&ty) else {
                        return Err(self.unsupported(p.span, format!("`.{f}` of a value that is not a record")));
                    };
                    let ir::TypeDef::Record(fs) = &prog.ty(t).def else {
                        return Err(self.unsupported(p.span, format!("`.{f}` of a value that is not a record")));
                    };
                    let Some(i) = fs.iter().position(|x| &x.name == f) else {
                        return Err(Diag::error("E-TYPE-MISMATCH", p.span, format!("no field `{f}`"))
                            .with_decl(self.decl.clone()));
                    };
                    ty = self.low.erase(&fs[i].ty);
                    decl = Some(Cow::from(&fs[i].ty));
                    path.push(PlaceStep::Field { ty: t, index: id32(i) });
                }
                ir::PlaceStep::Index(k) => match self.shallow(&ty) {
                    LTy::Map(kt, v) => {
                        path.push(PlaceStep::MapKey(self.expr_as(k, &kt)?));
                        ty = *v;
                        key = inner.as_ref().and_then(|t| within(t, Ty::key));
                        decl = inner.as_ref().and_then(|t| within(t, Ty::item));
                    }
                    LTy::List(v) => {
                        path.push(PlaceStep::ListIndex(self.expr_as(k, &LTy::Int)?));
                        ty = *v;
                        decl = inner.as_ref().and_then(|t| within(t, Ty::item));
                    }
                    other => {
                        return Err(Diag::error(
                            "E-TYPE-MISMATCH",
                            p.span,
                            format!("cannot write inside {}", self.low.show_ty(&self.zonk(&other))),
                        )
                        .with_decl(self.decl.clone()));
                    }
                },
            }
        }
        let is_state = matches!(root, PlaceRoot::State(_));
        let check = decl.filter(|d| is_state || ir::is_refined(prog, d)).map(|d| self.low.dty(&d));
        let key = key.filter(|k| ir::is_refined(prog, k)).map(|k| self.low.dty(&k));
        let around = around.into_iter().rev().flatten().collect();
        Ok(Place { root, path, ty, check, key, around })
    }
}
