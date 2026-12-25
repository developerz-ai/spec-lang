//! Conditions that bind names: `if seat.is(Held(by)) and by == me { .. }`.
//!
//! In the LIR a `match` binds, and nothing else. What stands left of `.is` is read once, before what the condition
//! decides, so a name keeps its value when the place it came from is written.

use super::{Code, R, id32};
use crate::node::*;
use crate::ty::LTy;
use crate::walk;
use spec_lang_ir as ir;
use spec_lang_ir::{BinOp, Callee, ExprKind as K};
use spec_lang_syntax::Span;
use spec_lang_types::Member;
use std::collections::BTreeSet;

/// What stands where a clause of `@guard` has not held.
type Unheld<'a, 'l, 'p> = &'a dyn Fn(&mut Code<'l, 'p>, &'p ir::Guard) -> R<Expr>;
/// What a condition decides, lowered where its names are in scope.
type Decided<'a, 'c, 'l, 'p, T> = &'a mut (dyn FnMut(&mut Code<'l, 'p>) -> R<T> + 'c);

/// Whether an `.is(..)` of `c` binds a name for what `c` decides.
pub(super) fn binds(c: &ir::Expr) -> bool {
    !bound(c).is_empty()
}

/// The names `c` binds.
fn bound(c: &ir::Expr) -> Vec<&str> {
    match &c.kind {
        K::Is { binds, .. } => binds.iter().map(String::as_str).collect(),
        K::Binary(BinOp::And, l, r) => bound(l).into_iter().chain(bound(r)).collect(),
        K::Premise(holds) => bound(holds),
        _ => Vec::new(),
    }
}

/// Whether the pattern takes every value of a local, and `then`, which stands behind it, reads nothing that it names: no
/// answer needs the local.
pub(super) fn is_idle<'a>(value: &Expr, pat: &Pat, then: impl Into<walk::Piece<'a>>) -> bool {
    if !matches!(value.kind, ExprKind::Local(_)) || !pat.takes_all() {
        return false;
    }
    let read = walk::locals(then).read;
    let is_unread = |step: &PatStep| !matches!(step, PatStep::Bind { name, .. } if read.contains(name));
    pat.steps.iter().all(is_unread)
}

/// The locals `e` reads.
fn locals<'p>(p: &'p ir::Program, e: &'p ir::Expr) -> BTreeSet<&'p str> {
    let mut out = BTreeSet::new();
    ir::visit::walk_expr(p, e, &mut |x| {
        if let K::Local(n) = &x.kind {
            out.insert(n.as_str());
        }
    });
    out
}

impl<'l, 'p> Code<'l, 'p> {
    /// `then` where `c` holds, else `els`: an expression of type `ty`. `els` may stand in several arms, so it is small.
    pub(super) fn held(
        &mut self,
        c: &'p ir::Expr,
        ty: &LTy,
        els: &Expr,
        then: Decided<'_, '_, 'l, 'p, Expr>,
    ) -> R<Expr> {
        let kind = match &c.kind {
            K::Binary(BinOp::And, l, r) if binds(c) => {
                return self.held(l, ty, els, &mut |code| code.held(r, ty, els, &mut *then));
            }
            K::Is { value, pattern, .. } if binds(c) => {
                let (scrutinee, pat, value) = self.matched(value, pattern, c.span, then)?;
                if is_idle(&scrutinee, &pat, &value) {
                    return Ok(value);
                }
                let mut arms = vec![Arm { pat, value }];
                if !arms[0].pat.takes_all() {
                    arms.push(Arm { pat: Pat::default(), value: els.clone() });
                }
                ExprKind::Match { scrutinee: Box::new(scrutinee), arms }
            }
            K::Premise(holds) if binds(c) && self.may_fail(holds) => return self.premise(holds, ty, els, then),
            K::Premise(holds) if binds(c) => return self.held(holds, ty, els, then),
            _ => ExprKind::If { cond: self.boxed(c)?, then: Box::new(then(self)?), els: Box::new(els.clone()) },
        };
        Ok(Expr::new(kind, ty.clone(), c.span))
    }

    /// [`Self::held`] of a condition that is false where it fails. What it binds is one value, `none` where it does not
    /// hold or fails, so that a failure of `then` stays one.
    fn premise(&mut self, c: &'p ir::Expr, ty: &LTy, els: &Expr, then: Decided<'_, '_, 'l, 'p, Expr>) -> R<Expr> {
        let (names, span) = (bound(c), c.span);
        let mut types = Vec::new();
        let no = |ty: &LTy| Expr::new(ExprKind::None, ty.clone(), span);
        // The types are known only where the names are in scope.
        self.held(c, &LTy::Unit, &Expr::new(ExprKind::Unit, LTy::Unit, span), &mut |code| {
            types = names.iter().map(|n| code.local(n, span)).collect::<R<_>>()?;
            Ok(Expr::new(ExprKind::Unit, LTy::Unit, span))
        })?;
        let all = LTy::Tuple(types.clone());
        let maybe = LTy::option(all.clone());
        let met = self.held(c, &maybe, &no(&maybe), &mut |_| {
            let local = |(n, t): (&&str, &LTy)| Expr::new(ExprKind::Local(n.to_string()), t.clone(), span);
            let value = Expr::new(ExprKind::Tuple(names.iter().zip(&types).map(local).collect()), all.clone(), span);
            Ok(Expr::new(ExprKind::Some(Box::new(value)), maybe.clone(), span))
        })?;
        let met = ExprKind::Else { value: Box::new(met), fallback: Box::new(no(&maybe)), unwrap: false };
        let option = self.low.prog.option_type;
        let inside = PathStep::VariantField { ty: option, tag: ir::SOME_TAG, index: 0 };
        let mut steps = vec![PatStep::Tag { path: Vec::new(), ty: option, tag: ir::SOME_TAG }];
        let mark = self.mark();
        for (i, (name, ty)) in names.iter().zip(&types).enumerate() {
            self.bind(name, ty.clone());
            let path = vec![inside.clone(), PathStep::TupleItem(id32(i))];
            steps.push(PatStep::Bind { name: name.to_string(), path, ty: ty.clone() });
        }
        let then = then(self)?;
        self.reset(mark);
        let arms = vec![Arm { pat: Pat { steps }, value: then }, Arm { pat: Pat::default(), value: els.clone() }];
        let scrutinee = Box::new(Expr::new(met, maybe, span));
        Ok(Expr::new(ExprKind::Match { scrutinee, arms }, ty.clone(), span))
    }

    /// Whether `e` can fail, as far as its own text and that of the `fn`s it calls that are one expression say. A yes may
    /// be wrong, a no never is.
    pub(super) fn may_fail(&self, e: &'p ir::Expr) -> bool {
        let p = self.low.prog;
        let (mut found, mut left, mut seen) = (false, vec![e], BTreeSet::new());
        while let Some(e) = left.pop() {
            ir::visit::walk_expr(p, e, &mut |x| match &x.kind {
                K::Index { .. } | K::Fail(_) | K::CallValue { .. } | K::Block(_) => found = true,
                K::Binary(op, ..) => {
                    found |=
                        !matches!(op, BinOp::And | BinOp::Or | BinOp::Implies | BinOp::Add | BinOp::Sub | BinOp::Mul)
                }
                K::Method { name, .. } | K::Prop { name, .. } => {
                    found |= match self.low.typed.member(x) {
                        Some(Member::Core(head)) => {
                            p.core.members.get(*head, name).is_none_or(|row| !row.fails.is_empty())
                        }
                        // A part that is not there stops the run, which is no failure.
                        Some(
                            Member::Field { .. }
                            | Member::VariantField { .. }
                            | Member::WorldState(_)
                            | Member::EventArg { .. }
                            | Member::Trace,
                        ) => false,
                        Some(Member::Decl(_) | Member::GroupItem(_)) | None => true,
                    };
                }
                K::Call { callee: Callee::Fn(f), .. } => match &p.func(*f).body {
                    ir::Body::Define(body) if seen.insert(*f) => left.push(body),
                    ir::Body::Define(_) => {}
                    _ => found = true,
                },
                K::Call { callee: Callee::Rule(_) | Callee::Effect(_), .. } => found = true,
                K::Lambda(l) => found |= matches!(p.lambda(*l).body, ir::LambdaBody::Block(_)),
                _ => {}
            });
        }
        found
    }

    /// `e`, which stands behind `guards`: where it reads a name one of them binds, inside that one's condition. The
    /// condition has held, and nothing was written since; `els` says what stands where it would not.
    pub(super) fn behind(&mut self, guards: &[&'p ir::Guard], e: &'p ir::Expr, els: Unheld<'_, 'l, 'p>) -> R<Expr> {
        let mut read = locals(self.low.prog, e);
        let mut needed = Vec::new();
        for g in guards.iter().rev() {
            if bound(&g.cond).iter().any(|n| read.contains(n)) {
                read.extend(locals(self.low.prog, &g.cond));
                g.error.args.iter().flatten().for_each(|a| read.extend(locals(self.low.prog, a)));
                needed.push(*g);
            }
        }
        needed.reverse();
        let ty = self.ty(e)?;
        self.inside(&needed, &ty, e, els)
    }

    fn inside(&mut self, guards: &[&'p ir::Guard], ty: &LTy, e: &'p ir::Expr, els: Unheld<'_, 'l, 'p>) -> R<Expr> {
        match guards {
            [] => self.expr(e),
            [g, rest @ ..] => {
                let unheld = els(self, g)?;
                self.held(&g.cond, ty, &unheld, &mut |code| code.inside(rest, ty, e, els))
            }
        }
    }

    /// `if cond then a else b`. Where several arms of the condition lead to `b`, what `a` gives is an Option first:
    /// `b` stands there once.
    pub(super) fn choice(&mut self, e: &ir::Expr, cond: &'p ir::Expr, a: &'p ir::Expr, b: &'p ir::Expr) -> R<Expr> {
        let (ty, span) = (self.ty(e)?, e.span);
        let els = self.expr(b)?;
        if matches!(cond.kind, K::Is { .. }) || els.ty == LTy::Never {
            return self.held(cond, &ty, &els, &mut |code| code.expr(a));
        }
        let maybe = LTy::option(ty.clone());
        let none = Expr::new(ExprKind::None, maybe.clone(), span);
        let value = self.held(cond, &maybe, &none, &mut |code| {
            let v = code.expr(a)?;
            if v.ty == LTy::Never {
                return Ok(v);
            }
            let span = v.span;
            Ok(Expr::new(ExprKind::Some(Box::new(v)), maybe.clone(), span))
        })?;
        let there = Pat {
            steps: vec![
                PatStep::Tag { path: Vec::new(), ty: self.low.prog.option_type, tag: ir::SOME_TAG },
                PatStep::Bind {
                    name: "$value".into(),
                    path: vec![PathStep::VariantField { ty: self.low.prog.option_type, tag: ir::SOME_TAG, index: 0 }],
                    ty: ty.clone(),
                },
            ],
        };
        let arms = vec![
            Arm { pat: there, value: Expr::new(ExprKind::Local("$value".into()), ty.clone(), span) },
            Arm { pat: Pat::default(), value: els },
        ];
        Ok(Expr::new(ExprKind::Match { scrutinee: Box::new(value), arms }, ty, span))
    }

    /// `if cond { then } else { els }`, in statements.
    pub(super) fn branch(
        &mut self,
        cond: &'p ir::Expr,
        then: &'p ir::Block,
        els: Option<&'p ir::Block>,
        span: Span,
        out: &mut Vec<Stmt>,
    ) -> R<()> {
        let Some(els) = els else {
            let held = self.held_block(cond, span, &mut |code| code.stmts(&then.stmts))?;
            out.push(held);
            return Ok(());
        };
        if let K::Is { value, pattern, .. } = &cond.kind {
            let els = self.stmts(&els.stmts)?;
            let (value, pat, then) = self.matched(value, pattern, span, &mut |code| code.stmts(&then.stmts))?;
            out.push(self.arms(value, pat, then, els, span));
            return Ok(());
        }
        // Several conditions lead to `els`: whether one did is kept, so that it stands there once. Where `then` leaves
        // the block nobody comes to ask; but a name of `els` stays inside it.
        let names = els.stmts.iter().any(|s| matches!(s.kind, ir::StmtKind::Let { .. }));
        let not = self.name("not");
        let flag = out.len();
        out.push(self.flag(&not, true, span));
        let mut leaves = false;
        let held = self.held_block(cond, span, &mut |code| {
            let then = code.stmts(&then.stmts)?;
            leaves = walk::diverges(&then) && !names;
            let set = (!leaves).then(|| code.set(&not, false, span));
            Ok(set.into_iter().chain(then).collect())
        })?;
        if leaves {
            out.remove(flag);
            out.push(held);
            out.extend(self.stmts(&els.stmts)?);
            return Ok(());
        }
        out.push(held);
        let cond = Expr::new(ExprKind::Local(not), LTy::Bool, span);
        out.push(Stmt::new(StmtKind::If { cond, then: self.block(els)?, els: None }, span));
        Ok(())
    }

    /// `while cond { body }`.
    pub(super) fn looped(&mut self, cond: &'p ir::Expr, body: &'p ir::Block, span: Span, out: &mut Vec<Stmt>) -> R<()> {
        let again = self.name("again");
        out.push(self.flag(&again, true, span));
        let held = self.held_block(cond, span, &mut |code| {
            let mut stmts = vec![code.set(&again, true, span)];
            stmts.extend(code.stmts(&body.stmts)?);
            Ok(stmts)
        })?;
        let stmts = vec![self.set(&again, false, span), held];
        let cond = Expr::new(ExprKind::Local(again), LTy::Bool, span);
        out.push(Stmt::new(StmtKind::While { cond, body: self.of(stmts, span) }, span));
        Ok(())
    }

    /// `then` where `c` holds, in statements.
    fn held_block(&mut self, c: &'p ir::Expr, span: Span, then: Decided<'_, '_, 'l, 'p, Vec<Stmt>>) -> R<Stmt> {
        match &c.kind {
            K::Binary(BinOp::And, l, r) if binds(c) => {
                self.held_block(l, span, &mut |code| Ok(vec![code.held_block(r, span, &mut *then)?]))
            }
            K::Is { value, pattern, .. } if binds(c) => {
                let (value, pat, then) = self.matched(value, pattern, span, then)?;
                Ok(self.arms(value, pat, then, Vec::new(), span))
            }
            _ => {
                let cond = self.expr(c)?;
                let then = then(self)?;
                Ok(Stmt::new(StmtKind::If { cond, then: self.of(then, span), els: None }, span))
            }
        }
    }

    /// `value`, `pattern` against it, and `then` where its names are in scope.
    fn matched<T>(
        &mut self,
        value: &'p ir::Expr,
        pattern: &'p ir::Pattern,
        span: Span,
        then: Decided<'_, '_, 'l, 'p, T>,
    ) -> R<(Expr, Pat, T)> {
        let value = self.expr(value)?;
        let mark = self.mark();
        let pat = self.pattern(pattern, &value.ty, span)?;
        let then = then(self)?;
        self.reset(mark);
        Ok((value, pat, then))
    }

    /// `match value { pat => { then }; _ => { els } }` as a statement. Its arms are values unless a `return` leaves one.
    fn arms(&self, value: Expr, pat: Pat, then: Vec<Stmt>, els: Vec<Stmt>, span: Span) -> Stmt {
        let all = pat.takes_all();
        let kind = if returns(&then) || returns(&els) {
            let mut arms = vec![StmtArm { pat, body: self.of(then, span) }];
            if !all {
                arms.push(StmtArm { pat: Pat::default(), body: self.of(els, span) });
            }
            StmtKind::Match { scrutinee: value, arms }
        } else {
            let ends = |never| if never { LTy::Never } else { LTy::Unit };
            let block = |stmts: Vec<Stmt>| {
                let ty = ends(walk::diverges(&stmts));
                Expr::new(ExprKind::Block(Block { stmts, ty: ty.clone(), span }), ty, span)
            };
            let mut arms = vec![Arm { pat, value: block(then) }];
            if !all {
                arms.push(Arm { pat: Pat::default(), value: block(els) });
            }
            let ty = ends(arms.iter().all(|a| a.value.ty == LTy::Never));
            StmtKind::Expr(Expr::new(ExprKind::Match { scrutinee: Box::new(value), arms }, ty, span))
        };
        Stmt::new(kind, span)
    }

    /// Statements inside statements.
    fn of(&self, stmts: Vec<Stmt>, span: Span) -> Block {
        Block { stmts, ty: self.returns.last().cloned().unwrap_or(LTy::Unit), span }
    }

    fn flag(&self, name: &str, value: bool, span: Span) -> Stmt {
        let value = Expr::new(ExprKind::Bool(value), LTy::Bool, span);
        Stmt::new(StmtKind::Let { name: name.into(), mutable: true, ty: LTy::Bool, check: None, value }, span)
    }

    fn set(&self, name: &str, value: bool, span: Span) -> Stmt {
        let place = Place {
            root: PlaceRoot::Local(name.into()),
            path: Vec::new(),
            ty: LTy::Bool,
            check: None,
            trusted: false,
            key: None,
            around: Vec::new(),
        };
        Stmt::new(StmtKind::Assign { place, value: Expr::new(ExprKind::Bool(value), LTy::Bool, span) }, span)
    }
}

/// Whether a `return` leaves the statements: one in a value of its own, or in a lambda, leaves only that.
fn returns(stmts: &[Stmt]) -> bool {
    stmts.iter().any(|s| match &s.kind {
        StmtKind::Return(_) => true,
        StmtKind::If { then, els, .. } => returns(&then.stmts) || els.as_ref().is_some_and(|b| returns(&b.stmts)),
        StmtKind::For { body, .. } | StmtKind::While { body, .. } => returns(&body.stmts),
        StmtKind::Match { arms, .. } => arms.iter().any(|a| returns(&a.body.stmts)),
        StmtKind::Let { .. }
        | StmtKind::Assign { .. }
        | StmtKind::Mutate { .. }
        | StmtKind::Expr(_)
        | StmtKind::Assert(_)
        | StmtKind::Expect { .. } => false,
    })
}
