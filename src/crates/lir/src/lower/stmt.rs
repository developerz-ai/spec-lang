//! Statements, blocks and places.

use super::atomic::held;
use super::cond::{binds, is_idle};
use super::member::items;
use super::number::count;
use super::{Code, R, id32};
use crate::node::*;
use crate::prim::Prim;
use crate::ty::{ClaimId, LTy};
use crate::walk;
use spec_lang_ir as ir;
use spec_lang_ir::{EngineOp, MutOp, StmtKind as S, Ty, within};
use std::borrow::Cow;

impl<'p> Code<'_, 'p> {
    /// A block whose `return` is its value, a `ty` (a body, a lambda, a block expression).
    pub(crate) fn value_block(&mut self, b: &'p ir::Block, ty: LTy) -> R<Block> {
        self.returns.push(ty.clone());
        let stmts = self.stmts(&b.stmts);
        self.returns.pop();
        Ok(Block { stmts: stmts?, ty, span: b.span })
    }

    /// A block inside statements: a `return` leaves the enclosing value block.
    pub(crate) fn block(&mut self, b: &'p ir::Block) -> R<Block> {
        let ty = self.returns.last().cloned().unwrap_or(LTy::Unit);
        Ok(Block { stmts: self.stmts(&b.stmts)?, ty, span: b.span })
    }

    /// What stands behind a statement that always leaves is left out: a pattern that takes any value, as in
    /// `if x.is(y) { return 1; }`, is no branch here.
    pub(crate) fn stmts(&mut self, stmts: &'p [ir::Stmt]) -> R<Vec<Stmt>> {
        let mark = self.mark();
        let mut out = Vec::new();
        let done = stmts.iter().try_for_each(|s| {
            let ended = out.last().is_some_and(|last| walk::diverges(std::slice::from_ref(last)));
            if ended { Ok(()) } else { self.stmt(s, &mut out).map(|()| without_idle(&mut out)) }
        });
        self.reset(mark);
        done.map(|()| out)
    }

    /// The statements `s` is: several where a condition binds names.
    fn stmt(&mut self, s: &'p ir::Stmt, out: &mut Vec<Stmt>) -> R<()> {
        let span = s.span;
        let kind = match &s.kind {
            S::Let { name, mutable, ty, value } => {
                let v = self.value(value, out)?;
                let check = ty.as_ref().map(|t| self.low.dty(t));
                let lty = ty.as_ref().map_or_else(|| v.ty.clone(), |t| self.low.erase(t));
                self.bind(name, lty.clone());
                StmtKind::Let { name: name.to_string(), mutable: *mutable, ty: lty, check, value: v }
            }
            S::Assign { place, value } => {
                let v = self.value(value, out)?;
                let to = self.place(place)?;
                let kind = match one_more(&to, &v) {
                    Some(item) => {
                        StmtKind::Mutate { place: to, op: Prim::ListPush, args: vec![item.clone()], was: None }
                    }
                    None => StmtKind::Assign { value: held(&to.ty, v), place: to },
                };
                self.ask_write(place, false, kind, out)
            }
            S::Mutate { place, op: ir_op, args } => {
                let args = self.exprs(args)?;
                let p = self.place(place)?;
                let Some(op) = mutation(&p.ty, *ir_op) else {
                    return Err(self.unsupported(span, format!("`{ir_op:?}` of this value")));
                };
                let is_keyed = ir::entries::is_keyed(self.low.prog, place, *ir_op);
                self.ask_write(place, is_keyed, StmtKind::Mutate { place: p, op, args, was: None }, out)
            }
            S::MemberCall { .. } => return Err(self.unsupported(span, s.kind.form())),
            S::Expr(e) if matches!(e.kind, ir::ExprKind::Atomic { .. }) => {
                let gives = self.atomic(e, false, out)?;
                if gives.ty == LTy::Unit {
                    return Ok(());
                }
                StmtKind::Expr(gives)
            }
            S::Expr(e) => match self.lending_stmt(e, out)? {
                true => return Ok(()),
                false => self.alone(e)?,
            },
            S::Return(v) => StmtKind::Return(v.as_ref().map(|e| self.value(e, out)).transpose()?),
            S::Assert(e) => StmtKind::Assert(self.expr(e)?),
            S::For { var, iter, body } => {
                let iter = items(self.expr(iter)?);
                let item = match &iter.ty {
                    LTy::List(item) => (**item).clone(),
                    _ => LTy::Never,
                };
                let mark = self.mark();
                self.bind(var, item.clone());
                let body = self.block(body);
                self.reset(mark);
                StmtKind::For { var: var.to_string(), ty: item, iter, body: body? }
            }
            S::Match { scrutinee, arms } => {
                let scrutinee = self.expr(scrutinee)?;
                let arms = arms.iter().map(|a| {
                    let mark = self.mark();
                    let pat = self.pattern(&a.pattern, &scrutinee.ty, a.span)?;
                    let body = self.block(&a.body)?;
                    self.reset(mark);
                    Ok(StmtArm { pat, body })
                });
                let arms = arms.collect::<R<_>>()?;
                StmtKind::Match { scrutinee, arms }
            }
            S::While { cond, body } if binds(cond) => return self.looped(cond, body, span, out),
            S::If { cond, then, els } if binds(cond) => {
                return self.branch(cond, then, els.as_ref(), span, out);
            }
            S::While { cond, body } => {
                let cond = self.expr(cond)?;
                StmtKind::While { cond, body: self.block(body)? }
            }
            S::If { cond, then, els } => {
                let cond = self.expr(cond)?;
                let then = self.block(then)?;
                let els = match els {
                    Some(b) => Some(self.block(b)?),
                    None => None,
                };
                StmtKind::If { cond, then, els }
            }
            S::Expect { subject, expect } => {
                let subject = self.expr(subject)?;
                let expect = self.expected(expect)?;
                StmtKind::Expect { subject, expect }
            }
        };
        out.push(Stmt::new(kind, span));
        Ok(())
    }

    /// A value as a statement. A `match` whose arms are of several types is none: its arms are statements.
    fn alone(&mut self, e: &'p ir::Expr) -> R<StmtKind> {
        let ir::ExprKind::Match { scrutinee, arms } = &e.kind else { return Ok(StmtKind::Expr(self.expr(e)?)) };
        if self.is_value(e)? {
            return Ok(StmtKind::Expr(self.expr(e)?));
        }
        let scrutinee = self.expr(scrutinee)?;
        let arms = arms.iter().map(|a| {
            let mark = self.mark();
            let pat = self.pattern(&a.pattern, &scrutinee.ty, a.span)?;
            let stmt = Stmt::new(self.alone(&a.value)?, a.value.span);
            self.reset(mark);
            Ok(StmtArm { pat, body: Block { stmts: vec![stmt], ty: LTy::Unit, span: a.value.span } })
        });
        let arms = arms.collect::<R<_>>()?;
        Ok(StmtKind::Match { scrutinee, arms })
    }

    /// Whether every arm that gives something gives one type, all the way in.
    fn is_value(&mut self, e: &'p ir::Expr) -> R<bool> {
        let ir::ExprKind::Match { arms, .. } = &e.kind else { return Ok(true) };
        let of = self.ty(e)?;
        for arm in arms {
            let t = self.ty(&arm.value)?;
            if t != LTy::Never && t != of || !self.is_value(&arm.value)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub(crate) fn expected(&mut self, e: &'p ir::Expect) -> R<Expected> {
        Ok(match e {
            ir::Expect::Value(x) => Expected::Value(self.expr(x)?),
            ir::Expect::Fail(f) => self.expected_failure(f)?,
        })
    }

    /// The declared type of a record of a layout. What its parts come to is asked wherever it stands, also where no type
    /// is written.
    fn layout(&self, ty: &LTy) -> Option<Ty> {
        let LTy::Named(t) = ty else { return None };
        let (of, _) = self.low.declared(*t);
        self.low.prog.layout_of(of).map(|_| Ty::Named(of, Vec::new()))
    }

    /// The place a statement writes, with every declared type and claim on
    /// the way to it. A record's field has the field's type wherever the
    /// record is; the root has the one its `state` or `var` writes.
    pub(super) fn place(&mut self, p: &'p ir::Place) -> R<Place> {
        let prog = self.low.prog;
        let (root, mut ty, mut decl): (PlaceRoot, LTy, Option<Cow<'p, Ty>>) = match &p.root {
            ir::PlaceRoot::State(s) => {
                let st = &prog.state(*s).ty;
                (PlaceRoot::State(*s), self.low.erase(st), Some(st.into()))
            }
            ir::PlaceRoot::Local { name, ty: written } => {
                let name = self.stand_in(name).to_string();
                let ty = self.local(&name, p.span)?;
                (PlaceRoot::Local(name), ty, written.as_ref().map(Cow::from))
            }
            ir::PlaceRoot::Device(d) => {
                let of = Ty::Named(prog.device(*d).ty, Vec::new());
                (self.registers(*d), self.low.erase(&of), Some(Cow::Owned(of)))
            }
        };
        let mut path = Vec::new();
        let mut key = None;
        let mut around: Vec<Vec<(u32, ClaimId)>> = Vec::new();
        for (depth, step) in p.path.iter().enumerate() {
            let known = decl.or_else(|| self.layout(&ty).map(Cow::Owned));
            let (inner, claims) = known.map_or((None, Vec::new()), |d| {
                let (inner, claims) = self.low.open(d);
                (Some(inner), claims)
            });
            around.push(claims.into_iter().map(|c| (id32(depth), c)).collect());
            key = None;
            match step {
                ir::PlaceStep::Field(f) => {
                    let field = match &ty {
                        LTy::Named(t) => match &prog.ty(self.low.declared(*t).0).def {
                            ir::TypeDef::Record(fs) => fs.iter().position(|x| &x.name == f).map(|i| (*t, i, fs)),
                            _ => None,
                        },
                        _ => None,
                    };
                    let Some((t, i, fs)) = field else {
                        return Err(self.unsupported(p.span, format!("`.{f}` of a value that is not a record")));
                    };
                    ty = self.low.field(t, &fs[i].ty);
                    let args = match inner.as_deref() {
                        Some(Ty::Named(_, args)) => args.clone(),
                        _ => self.low.declared(t).1.map(|args| args.said.clone()).unwrap_or_default(),
                    };
                    decl = Some(fs[i].ty.subst(&args));
                    path.push(PlaceStep::Field { ty: t, index: id32(i) });
                }
                ir::PlaceStep::Index(k) => match ty {
                    LTy::Map(_, v) => {
                        path.push(PlaceStep::MapKey(self.expr(k)?));
                        ty = *v;
                        key = inner.as_ref().and_then(|t| within(t, Ty::key));
                        decl = inner.as_ref().and_then(|t| within(t, Ty::item));
                    }
                    LTy::List(v) => {
                        path.push(PlaceStep::ListIndex(count(self.expr(k)?)));
                        ty = *v;
                        decl = inner.as_ref().and_then(|t| within(t, Ty::item));
                    }
                    LTy::Array(v, _) => {
                        path.push(PlaceStep::ArrayIndex(count(self.expr(k)?)));
                        ty = *v;
                        decl = inner.as_ref().and_then(|t| within(t, Ty::item));
                    }
                    _ => return Err(self.unsupported(p.span, "a write inside this value")),
                },
            }
        }
        let is_state = matches!(root, PlaceRoot::State(_));
        let check = decl.filter(|d| is_state || ir::is_refined(prog, d)).map(|d| self.low.dty(&d));
        let key = key.filter(|k| ir::is_refined(prog, k)).map(|k| self.low.dty(&k));
        let around = around.into_iter().rev().flatten().collect();
        Ok(Place { root, path, ty, check, trusted: false, key, around })
    }
}

fn mutation(of: &LTy, op: MutOp) -> Option<Prim> {
    Some(match (of, op) {
        (LTy::List(_), MutOp::Push) => Prim::ListPush,
        (LTy::List(_), MutOp::Insert) => Prim::ListInsert,
        (LTy::List(_), MutOp::Remove) => Prim::ListRemove,
        (LTy::Set(_), MutOp::Insert) => Prim::SetInsert,
        (LTy::Set(_), MutOp::Remove) => Prim::SetRemove,
        (LTy::Map(..), MutOp::Remove) => Prim::MapRemove,
        _ => return None,
    })
}

/// The item, where the new value of all of a place is what it holds with one more behind: `xs = xs + [x]` is `xs.push(x)`.
/// A push reads the place last, so making the item has to leave it as it is.
fn one_more<'e>(place: &Place, value: &'e Expr) -> Option<&'e Expr> {
    let ExprKind::Prim { op: Prim::ListConcat, args, .. } = &value.kind else { return None };
    let [Expr { kind: held, .. }, Expr { kind: ExprKind::List(more), .. }] = args.as_slice() else { return None };
    let is_same = match (&place.root, held) {
        (PlaceRoot::Local(n), ExprKind::Local(read)) => n == read,
        (PlaceRoot::State(s), ExprKind::State(read)) => s == read,
        _ => false,
    };
    if let [item] = more.as_slice()
        && is_same
        && place.path.is_empty()
        && leaves(item, &place.root)
    {
        Some(item)
    } else {
        None
    }
}

/// Whether nothing that `e` does can write to `root`. Of a state that is said only where no rule, no function value and
/// nothing outside is called: what those write does not stand here.
fn leaves(e: &Expr, root: &PlaceRoot) -> bool {
    let state = match root {
        // Nobody else writes to a local: what is lent of it comes back by a statement beside the call.
        PlaceRoot::Local(name) => return !walk::locals(e).written.contains(name),
        PlaceRoot::State(state) => *state,
    };
    let mut is_left = true;
    walk::stmts(e, &mut |s| {
        if let StmtKind::Assign { place, .. } | StmtKind::Mutate { place, .. } = &s.kind {
            is_left &= !matches!(place.root, PlaceRoot::State(written) if written == state);
        }
    });
    walk::exprs(e, &mut |x| {
        is_left &= match &x.kind {
            // What it does when it is called stands in it.
            ExprKind::Lambda(_) => true,
            ExprKind::Engine { op, .. } => {
                matches!(op, EngineOp::IdFresh | EngineOp::RandomInt | EngineOp::RandomToken)
            }
            ExprKind::CallRule { .. }
            | ExprKind::Effect { .. }
            | ExprKind::Emit { .. }
            | ExprKind::Start { .. }
            | ExprKind::Step { .. }
            | ExprKind::Await { .. }
            | ExprKind::All { .. }
            | ExprKind::Race { .. } => false,
            _ => !matches!(x.ty, LTy::Func(..)),
        };
    });
    is_left
}

/// Puts the one arm of a last `match` in its place when nothing hangs on what is matched. An arm of statements stays where
/// a name that it gives could meet one of the statements to come.
fn without_idle(out: &mut Vec<Stmt>) {
    let is_let = |s: &Stmt| matches!(s.kind, StmtKind::Let { .. });
    let Some(last) = out.last() else { return };
    let there = match &last.kind {
        StmtKind::Match { scrutinee, arms }
            if let [StmtArm { pat, body }] = arms.as_slice()
                && is_idle(scrutinee, pat, body)
                && (walk::diverges(&body.stmts) || !body.stmts.iter().any(is_let)) =>
        {
            body.stmts.clone()
        }
        StmtKind::Expr(Expr { kind: ExprKind::Match { scrutinee, arms }, .. })
            if let [Arm { pat, value }] = arms.as_slice()
                && is_idle(scrutinee, pat, value) =>
        {
            vec![Stmt { kind: StmtKind::Expr(value.clone()), ..last.clone() }]
        }
        _ => return,
    };
    out.pop();
    out.extend(there);
}
