//! A place that a call changes. The LIR has no such parameter: the rule takes the value, and gives behind its reply what
//! it leaves; the caller writes that back when the call has succeeded. `add(mut counts[i], by: 2)` is
//! `counts[i] = add(counts[i], by: 2)`.

use super::atomic::giving;
use super::{Code, Lowerer, R, id32};
use crate::node::*;
use crate::prim::Prim;
use crate::ty::{DTy, LTy};
use crate::walk::{assigned, diverges, mentions, returns};
use spec_lang_ir as ir;
use spec_lang_ir::visit::walk_expr;
use spec_lang_ir::{Args, Callee, DeclRef, ExprKind as K, Mode, Name, PlaceRoot as Root, RuleId};
use spec_lang_syntax::Span;

/// What a rule with places among its parameters gives: a tuple of its reply, unless that is `()`, and of what it leaves
/// in each place, in the order of the parameters. One of them alone is itself.
#[derive(Debug)]
pub(super) struct Gives {
    /// `Never` of a rule that only fails.
    reply: LTy,
    left: Vec<LTy>,
}

impl Gives {
    fn has_reply(&self) -> bool {
        !matches!(self.reply, LTy::Unit | LTy::Never)
    }

    fn is_alone(&self) -> bool {
        usize::from(self.has_reply()) + self.left.len() == 1
    }

    pub(super) fn ty(&self) -> LTy {
        let reply = self.has_reply().then_some(&self.reply);
        let mut all: Vec<LTy> = reply.into_iter().chain(&self.left).cloned().collect();
        if self.is_alone() { all.remove(0) } else { LTy::Tuple(all) }
    }

    /// The check of all of it: what the reply is declared as, and of each place what its parameter says. `None` where
    /// a reply has no declared type.
    pub(super) fn check(&self, reply: Option<DTy>, left: Vec<DTy>) -> Option<DTy> {
        let reply = if self.has_reply() { Some(reply?) } else { None };
        let mut all: Vec<DTy> = reply.into_iter().chain(left).collect();
        Some(if self.is_alone() { all.remove(0) } else { DTy::Tuple(all) })
    }

    fn part(&self, gave: &Expr, i: usize, ty: &LTy) -> Expr {
        if self.is_alone() {
            return gave.clone();
        }
        let path = vec![PathStep::TupleItem(id32(i))];
        Expr::new(ExprKind::Project { value: Box::new(gave.clone()), path }, ty.clone(), gave.span)
    }

    /// The reply in what a call gave.
    fn reply_in(&self, gave: &Expr) -> Expr {
        if self.has_reply() { self.part(gave, 0, &self.reply) } else { Expr::new(ExprKind::Unit, LTy::Unit, gave.span) }
    }

    /// What it left in the `i`-th place.
    fn left_in(&self, gave: &Expr, i: usize) -> Expr {
        self.part(gave, i + usize::from(self.has_reply()), &self.left[i])
    }
}

/// A call that changes a place.
struct Lending<'p> {
    of: RuleId,
    /// Which rule that is here: of a generic one, the instance.
    rule: RuleId,
    args: &'p Args,
    gives: Gives,
}

/// The parameters that are places, in their order.
fn places(params: &[ir::Param]) -> impl Iterator<Item = &ir::Param> {
    params.iter().filter(|x| x.mode == Mode::Mut)
}

impl Lowerer<'_> {
    /// What `r` gives, when it changes places.
    pub(super) fn gives(&mut self, r: RuleId) -> R<Option<Gives>> {
        let d = self.prog.rule(r);
        let left: Vec<LTy> = places(&d.params).map(|x| self.erase(&x.ty)).collect();
        if left.is_empty() {
            return Ok(None);
        }
        Ok(Some(Gives { reply: self.result(DeclRef::Rule(r), d.result.as_ref())?, left }))
    }

    /// The declared types of the places of `params`.
    pub(super) fn left(&mut self, params: &[ir::Param]) -> Vec<DTy> {
        places(params).map(|x| self.dty(&x.ty)).collect()
    }
}

/// The locals that a call somewhere in `e` changes.
pub(super) fn changed(prog: &ir::Program, e: &ir::Expr) -> Vec<Name> {
    let mut out = Vec::new();
    walk_expr(prog, e, &mut |x| {
        if let K::Borrow { mutable: true, place: ir::Place { root: Root::Local { name, .. }, .. } } = &x.kind {
            out.push(*name);
        }
    });
    out
}

/// Whether what `e` gives is the same before and after a call that changes the locals `changed`.
fn is_settled(e: &Expr, changed: &[String]) -> bool {
    match &e.kind {
        ExprKind::Unit | ExprKind::Bool(_) | ExprKind::Int(_) | ExprKind::Text(_) | ExprKind::Const(_) => true,
        ExprKind::Variant { .. } | ExprKind::None => true,
        ExprKind::Local(n) => !changed.contains(n),
        _ => false,
    }
}

impl<'p> Code<'_, 'p> {
    /// The call that `e` is, when it changes a place.
    fn lends(&mut self, e: &'p ir::Expr) -> R<Option<Lending<'p>>> {
        let K::Call { callee: Callee::Rule(of), targs, args } = &e.kind else { return Ok(None) };
        let own = self.low.called(e, targs);
        let gives = self.low.with_args(own.clone(), |low| low.gives(*of))?;
        Ok(gives.map(|gives| Lending { of: *of, rule: self.low.rule_instance(*of, own), args, gives }))
    }

    /// The value of `e`. What a call in it does to a place stands before it, in `out`.
    pub(super) fn value(&mut self, e: &'p ir::Expr, out: &mut Vec<Stmt>) -> R<Expr> {
        match self.lends(e)? {
            Some(call) => self.lending(call, e.span, out),
            None => self.expr(e),
        }
    }

    /// Whether `e` is a call that changes a place, which then stands in `out`.
    pub(super) fn lending_stmt(&mut self, e: &'p ir::Expr, out: &mut Vec<Stmt>) -> R<bool> {
        let Some(call) = self.lends(e)? else { return Ok(false) };
        let reply = self.lending(call, e.span, out)?;
        if reply.ty == LTy::Never {
            out.push(Stmt::new(StmtKind::Expr(reply), e.span));
        }
        Ok(true)
    }

    /// `e` as one expression, when it is a call that changes a place.
    pub(super) fn lending_expr(&mut self, e: &'p ir::Expr) -> R<Option<Expr>> {
        let Some(call) = self.lends(e)? else { return Ok(None) };
        let (mark, span, mut stmts) = (self.mark(), e.span, Vec::new());
        let reply = self.lending(call, span, &mut stmts);
        self.reset(mark);
        Ok(Some(giving(stmts, reply?, span)))
    }

    /// The call, and behind it the writes: each place takes what the rule left there, its claims kept, in the order of
    /// the parameters. Gives the reply.
    fn lending(&mut self, call: Lending<'p>, span: Span, out: &mut Vec<Stmt>) -> R<Expr> {
        let Lending { of, rule, args, gives } = call;
        let prog = self.low.prog;
        // The checker lets no program come here with other places than the rule asks for.
        let is_lent = |a: &Option<ir::Expr>| matches!(a, Some(a) if matches!(a.kind, K::Borrow { mutable: true, .. }));
        if !prog.rule(of).params.iter().zip(args.iter()).all(|(x, a)| (x.mode == Mode::Mut) == is_lent(a)) {
            return Err(self.unsupported(span, "a call that lends other places than the rule asks for"));
        }
        let changed: Vec<Name> = args.iter().flatten().flat_map(|a| changed(prog, a)).collect();
        let changed: Vec<String> = changed.into_iter().map(|n| self.stand_in(&n).to_string()).collect();
        let (mut given, mut places) = (vec![None; args.len()], Vec::new());
        // They run as they are written, and the call has them by parameter.
        let in_order = args.written().is_sorted();
        for i in args.written().iter().map(|i| *i as usize) {
            let Some(Some(a)) = args.get(i) else { continue };
            let mut value = if let K::Borrow { mutable: true, place: at } = &a.kind {
                let mut place = self.place(at)?;
                self.hold_keys(&mut place, &changed, &mut given, out);
                let value = self.read(&place, at.span)?;
                places.push((i, at, place));
                value
            } else {
                self.expr(a)?
            };
            if !in_order && !is_settled(&value, &changed) {
                value = self.hold("argument", value, out);
            }
            given[i] = Some(value);
        }
        places.sort_by_key(|(i, ..)| *i);
        let call = self.ask_call(of, ExprKind::CallRule { rule, args: given }, gives.ty(), span)?;
        if gives.reply == LTy::Never {
            return Ok(Expr::new(call, LTy::Never, span));
        }
        let mut gave = Expr::new(call, gives.ty(), span);
        if !gives.is_alone() {
            gave = self.hold("gave", gave, out);
        }
        for (i, (_, at, place)) in places.into_iter().enumerate() {
            let value = gives.left_in(&gave, i);
            let kind = self.ask_write(at, false, StmtKind::Assign { place, value }, out);
            out.push(Stmt::new(kind, at.span));
        }
        Ok(gives.reply_in(&gave))
    }

    /// The keys of `place` are worked out once and before the call, so what the call may change goes into a local; so does
    /// what stands before it, for the order to stay.
    fn hold_keys(&mut self, place: &mut Place, changed: &[String], given: &mut [Option<Expr>], out: &mut Vec<Stmt>) {
        let mut keys: Vec<&mut Expr> = Vec::new();
        for step in &mut place.path {
            match step {
                PlaceStep::MapKey(k) | PlaceStep::ListIndex(k) | PlaceStep::ArrayIndex(k) => keys.push(k),
                PlaceStep::Field { .. } => {}
            }
        }
        if keys.iter().all(|k| is_settled(k, changed)) {
            return;
        }
        for x in given.iter_mut().flatten().filter(|x| !is_settled(x, changed)) {
            *x = self.hold("argument", x.clone(), out);
        }
        for k in keys.into_iter().filter(|k| !is_settled(k, changed)) {
            *k = self.hold("key", k.clone(), out);
        }
    }

    /// What is at `place`.
    pub(super) fn read(&mut self, place: &Place, span: Span) -> R<Expr> {
        let prog = self.low.prog;
        let mut at = match &place.root {
            PlaceRoot::State(s) => Expr::new(ExprKind::State(*s), self.low.held_by(*s), span),
            PlaceRoot::Local(n) => Expr::new(ExprKind::Local(n.clone()), self.local(n, span)?, span),
        };
        for step in &place.path {
            let inside = at.ty.clone();
            at = match (step, inside) {
                (PlaceStep::Field { ty, index }, _) => {
                    let ir::TypeDef::Record(fields) = &prog.ty(self.low.declared(*ty).0).def else {
                        return Err(self.unsupported(span, "a field of a value that is not a record"));
                    };
                    let field = &fields[*index as usize];
                    let (ty, index, name) = (*ty, *index, field.name.to_string());
                    let of = self.low.field(ty, &field.ty);
                    Expr::new(ExprKind::Field { recv: Box::new(at), ty, index, name }, of, span)
                }
                (PlaceStep::MapKey(k), LTy::Map(_, v)) => Expr::prim(Prim::MapIndex, vec![at, k.clone()], *v, span),
                (PlaceStep::ListIndex(k), LTy::List(v)) => Expr::prim(Prim::ListIndex, vec![at, k.clone()], *v, span),
                (PlaceStep::ArrayIndex(k), LTy::Array(v, _)) => {
                    Expr::prim(Prim::ArrayIndex, vec![at, k.clone()], *v, span)
                }
                _ => return Err(self.unsupported(span, "a part of this value")),
            };
        }
        Ok(at)
    }

    /// The body of a rule with `params`, some of which are places: each is a local, which `body` changes, and what is in
    /// them where it ends stands behind the reply.
    pub(super) fn leaving(
        &mut self,
        params: &'p [ir::Param],
        gives: &Gives,
        body: impl FnOnce(&mut Self) -> R<Expr>,
    ) -> R<Expr> {
        let (mark, mut stmts, mut left) = (self.mark(), Vec::new(), Vec::new());
        for (x, ty) in places(params).zip(&gives.left) {
            let name = self.name(&x.name);
            self.bind(&name, ty.clone());
            let value = Expr::new(ExprKind::Local(x.name.to_string()), ty.clone(), x.span);
            let kind = StmtKind::Let { name: name.clone(), mutable: true, ty: ty.clone(), check: None, value };
            stmts.push(Stmt::new(kind, x.span));
            left.push(Expr::new(ExprKind::Local(name.clone()), ty.clone(), x.span));
            self.stands_for.push((x.name, name));
        }
        let body = body(self);
        self.stands_for.clear();
        self.reset(mark);
        let body = body?;
        let (ty, span) = (gives.ty(), body.span);
        let leave = Leave { left, ty: ty.clone(), is_alone: gives.is_alone() };
        let own = match body.kind {
            ExprKind::Block(b) => b.stmts,
            _ => vec![Stmt::new(StmtKind::Return(Some(body)), span)],
        };
        stmts.extend(leave.stmts(own));
        // Where a body has a reply, every way through it ends in a `return`.
        if !gives.has_reply() && !diverges(&stmts) {
            stmts.push(leave.with(None, span));
        }
        leave.left.iter().for_each(|x| begin_where_written(&mut stmts, x));
        Ok(Expr::new(ExprKind::Block(Block { stmts, ty: ty.clone(), span }), ty, span))
    }

    /// A condition of `@post`, which stands behind what the rule gave, the local `result`: there `result` is the reply,
    /// and a parameter that is a place is what the rule left in it.
    pub(super) fn promised(&mut self, params: &'p [ir::Param], gives: &Gives, cond: &'p ir::Expr) -> R<Expr> {
        let (mark, span, mut stmts) = (self.mark(), cond.span, Vec::new());
        let gave = Expr::new(ExprKind::Local(RESULT.into()), gives.ty(), span);
        let reply = (Name::new(RESULT), gives.reply_in(&gave));
        let left = places(params).enumerate().map(|(i, x)| (x.name, gives.left_in(&gave, i)));
        for (of, value) in std::iter::once(reply).chain(left) {
            if let ExprKind::Local(name) = self.hold(&of, value, &mut stmts).kind {
                self.stands_for.push((of, name));
            }
        }
        let cond = self.expr(cond);
        self.stands_for.clear();
        self.reset(mark);
        stmts.push(Stmt::new(StmtKind::Return(Some(cond?)), span));
        Ok(Expr::new(ExprKind::Block(Block { stmts, ty: LTy::Bool, span }), LTy::Bool, span))
    }
}

/// A place that the body writes over before anything reads it begins there: what the caller has in it is not copied.
fn begin_where_written(stmts: &mut Vec<Stmt>, left: &Expr) {
    let ExprKind::Local(name) = &left.kind else { return };
    let Some(copy) = stmts.iter().position(|s| matches!(&s.kind, StmtKind::Let { name: n, .. } if n == name)) else {
        return;
    };
    let Some(first) = (copy + 1..stmts.len()).find(|i| mentions(&stmts[*i..=*i], name)) else { return };
    let StmtKind::Assign { place, value } = &stmts[first].kind else { return };
    let whole = place.path.is_empty() && place.check.is_none() && place.around.is_empty();
    if !whole || mentions(value, name) || returns(&stmts[copy..first]) {
        return;
    }
    let mutable = assigned(&stmts[first + 1..]).contains(name);
    let (name, ty, value) = (name.clone(), place.ty.clone(), value.clone());
    stmts[first].kind = StmtKind::Let { name, mutable, ty, check: None, value };
    stmts.remove(copy);
}

/// What a `@post` calls what the rule gave.
pub(super) const RESULT: &str = "result";

/// How a body ends.
struct Leave {
    left: Vec<Expr>,
    ty: LTy,
    is_alone: bool,
}

impl Leave {
    /// `return` of the reply and the places.
    fn with(&self, reply: Option<Expr>, span: Span) -> Stmt {
        let mut all: Vec<Expr> = reply.into_iter().chain(self.left.iter().cloned()).collect();
        let gives = if self.is_alone { all.remove(0) } else { Expr::new(ExprKind::Tuple(all), self.ty.clone(), span) };
        Stmt::new(StmtKind::Return(Some(gives)), span)
    }

    /// `stmts`, every `return` of them with the places.
    fn stmts(&self, stmts: Vec<Stmt>) -> Vec<Stmt> {
        let mut out = Vec::new();
        for mut s in stmts {
            s.kind = match s.kind {
                StmtKind::Return(v) => {
                    out.extend(self.ends(v, s.span));
                    continue;
                }
                StmtKind::If { cond, then, els } => {
                    StmtKind::If { cond, then: self.block(then), els: els.map(|b| self.block(b)) }
                }
                StmtKind::For { var, ty, iter, body } => StmtKind::For { var, ty, iter, body: self.block(body) },
                StmtKind::While { cond, body } => StmtKind::While { cond, body: self.block(body) },
                StmtKind::Match { scrutinee, arms } => {
                    let arms = arms.into_iter().map(|a| StmtArm { pat: a.pat, body: self.block(a.body) }).collect();
                    StmtKind::Match { scrutinee, arms }
                }
                other => other,
            };
            out.push(s);
        }
        out
    }

    /// `return v`. A `v` that only fails gives nothing; one that is `()` runs, and is no reply.
    fn ends(&self, v: Option<Expr>, span: Span) -> Vec<Stmt> {
        match v {
            Some(v) if v.ty == LTy::Never => vec![Stmt::new(StmtKind::Expr(v), span)],
            Some(v) if v.ty != LTy::Unit => vec![self.with(Some(v), span)],
            Some(v) if !matches!(v.kind, ExprKind::Unit) => {
                vec![Stmt::new(StmtKind::Expr(v), span), self.with(None, span)]
            }
            _ => vec![self.with(None, span)],
        }
    }

    fn block(&self, b: Block) -> Block {
        Block { stmts: self.stmts(b.stmts), ty: self.ty.clone(), span: b.span }
    }
}
