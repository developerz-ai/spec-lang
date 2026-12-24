//! Expressions: whose rows each is made of.

use super::Holds;
use super::body::Walk;
use super::branch::Way;
use super::flow::{Flow, Truths, Val};
use super::held;
use super::place::Sink;
use super::term::{Fact, Facts, Term};
use crate::ElseKind;
use crate::ty::Type;
use spec_lang_ir::{BinOp, CmpOp, Expr, ExprKind, InterpPart, LambdaBody, LambdaId, Name, UnOp};
use std::rc::Rc;

impl<'p> Walk<'_, 'p> {
    pub(super) fn expr(&mut self, e: &'p Expr) -> Val {
        let mut v = self.kind(e);
        if v.term.as_ref().is_some_and(Term::is_too_large) {
            v.term = None;
        }
        v.fields.retain(|_, t| !t.is_too_large());
        v
    }

    pub(super) fn all(&mut self, xs: impl IntoIterator<Item = &'p Expr>) -> Flow {
        xs.into_iter().fold(Flow::default(), |out, x| out.join(self.expr(x).all()))
    }

    fn kind(&mut self, e: &'p Expr) -> Val {
        match &e.kind {
            ExprKind::Unit
            | ExprKind::Bool(_)
            | ExprKind::Int(_)
            | ExprKind::Num(_)
            | ExprKind::Text(_)
            | ExprKind::Lit(_)
            | ExprKind::Variant { .. }
            | ExprKind::Generic(_)
            | ExprKind::Hole { .. }
            | ExprKind::DeviceWrites(_)
            | ExprKind::LiveValues { .. } => Val::default(),
            ExprKind::EffectRead(_) => {
                self.known.varies = true;
                Val::default()
            }
            ExprKind::Interp(parts) => {
                let parts = parts.iter().filter_map(|p| if let InterpPart::Expr(x) = p { Some(x) } else { None });
                Val::of(self.all(parts))
            }
            ExprKind::Local(name) | ExprKind::Take { name, .. } => self.local(name),
            ExprKind::Const(c) => Val { term: Some(Term::Const(*c)), ..Val::default() },
            ExprKind::State(s) => self.state(*s, e.span),
            ExprKind::Call { callee, targs, args } => self.call(*callee, targs, args, e.span),
            ExprKind::CallValue { callee, args } => {
                let given = self.all(args);
                self.apply(&given);
                Val::of(self.expr(callee).all().join(given))
            }
            ExprKind::Method { recv, name, args } => {
                self.member(e, recv, name, args.iter().map(|a| (a.name.as_deref(), &a.value)).collect())
            }
            ExprKind::Prop { recv, name } => self.member(e, recv, name, Vec::new()),
            ExprKind::Index { recv, key } => {
                let ExprKind::State(s) = &recv.kind else {
                    let of = self.expr(recv);
                    let flow = of.all().join(self.expr(key).all());
                    if let Some(Type::Array(..)) = self.pass.typed.ty(recv) {
                        self.stop(flow.clone(), e.span, "whether it is there");
                    }
                    self.halt(flow.clone(), e.span, "whether it is there");
                    // It goes on only where there is one.
                    return if of.each.is_some() { self.one_of_them(&of).with(flow) } else { Val::of(flow) };
                };
                let key = self.expr(key);
                let v = self.entry(*s, &key, e.span);
                self.has_to_be_there(*s, &key, v.all(), e.span);
                v
            }
            ExprKind::With { recv, fields } => self.with(recv, fields),
            ExprKind::TryCall(x) => {
                let (v, failed, facts) = self.caught(x);
                Val::of(self.leaving(&facts, v.all()).join(failed))
            }
            ExprKind::Lambda(l) => {
                let given = self.applied(e.span);
                let params = vec![Val::of(given); self.pass.p.lambda(*l).params.len()];
                Val::of(self.lambda(*l, params).all())
            }
            ExprKind::Unary(op, x) => {
                let v = self.expr(x);
                let truths = Rc::new(Truths { yes: v.truths.no.clone(), no: v.truths.yes.clone() });
                let truths = if *op == UnOp::Not { truths } else { Rc::default() };
                Val { truths, ..Val::of(v.all()) }
            }
            // What it was before the body is known by now.
            ExprKind::Old(x) => self.olds.get(&x.id).cloned().unwrap_or_else(|| self.expr(x)),
            ExprKind::ArrayFill(x) | ExprKind::Premise(x) | ExprKind::Quant(x, _) => Val::of(self.expr(x).all()),
            ExprKind::Mint { value, .. } => self.expr(value),
            ExprKind::Binary(op, l, r) => self.binary(e, *op, l, r),
            ExprKind::Around { x: l, by: r } => {
                let flow = self.all([&**l, &**r]);
                if is_a_float(self.pass.typed.ty(l)) {
                    self.halt(flow.clone(), e.span, "whether there is an answer");
                }
                Val::of(flow)
            }
            ExprKind::Range { lo: l, hi: r, .. } => Val::of(self.all([&**l, &**r])),
            ExprKind::Compare(first, rest) => self.compare(first, rest),
            ExprKind::Is { value, pattern, .. } => {
                let v = self.expr(value);
                let before = self.stand.facts.clone();
                let asked = self.pattern(pattern, &v);
                let yes = self.stand.facts.beyond(&before);
                self.stand.facts = before;
                self.asked(v.all().join(asked), Truths { yes, no: Vec::new() })
            }
            ExprKind::Tuple(xs) | ExprKind::List(xs) | ExprKind::SetOf(xs) => Val::of(self.all(xs)),
            ExprKind::MapOf(pairs) => Val::of(self.all(pairs.iter().flat_map(|(k, v)| [k, v]))),
            ExprKind::If { cond, then, els } => {
                let c = &self.expr(cond);
                let ways = [(&**then, &c.truths.yes), (&**els, &c.truths.no)];
                let ways =
                    ways.map(|(x, known)| -> Way<'_, Self> { Box::new(move |w| w.value_where(c.all(), known, x)) });
                let mark = self.stand.env.len();
                let v = self.one_of(ways);
                self.stand.env.truncate(mark);
                v.unwrap_or_default().with(c.all())
            }
            ExprKind::Else { value, fallback, .. } => self.or_else(e, value, fallback),
            ExprKind::Fail(f) => {
                let data = self.data(f);
                self.halt(data, e.span, &format!("the error `{}`", f.error.name));
                self.stand.is_gone = true;
                Val::default()
            }
            ExprKind::Match { scrutinee, arms } => {
                let v = &self.expr(scrutinee);
                let ways = arms.iter().map(|a| -> Way<'_, Self> {
                    Box::new(move |w| {
                        let asked = w.pattern(&a.pattern, v);
                        w.value_where(v.all().join(asked), &[], &a.value)
                    })
                });
                self.one_of(ways).unwrap_or_default().with(v.all())
            }
            ExprKind::Block(b) => self.value_of(b),
            ExprKind::Emit { event, args } => self.emit(*event, args, e.span),
            ExprKind::Start { task, args } => self.start(*task, args, e.span),
            ExprKind::All { branches } => Val::of(self.all(branches.iter().map(|b| &b.value))),
            ExprKind::Race { branches, timeout } => {
                // Only one of them is known to end.
                let mut out = self.all(timeout.as_deref());
                if let Some(t) = timeout.as_deref()
                    && !matches!(t.kind, ExprKind::Num(_) | ExprKind::Int(_))
                {
                    self.stop(out.clone(), t.span, "whether it waits");
                }
                for b in branches {
                    let (facts, is_gone) = (self.stand.facts.clone(), self.stand.is_gone);
                    out.add(self.expr(&b.value).all());
                    (self.stand.facts, self.stand.is_gone) = (facts, is_gone);
                }
                Val::of(out)
            }
            ExprKind::Liveness { within, pred, .. } => {
                Val::of(self.all(within.as_deref().into_iter().chain([&**pred])))
            }
            ExprKind::Borrow { place, .. } => self.read_place(place),
            ExprKind::Atomic { place, args, .. } => {
                let given = Val::of(self.all(args));
                self.write(place, given.clone(), e.span, false);
                self.read_place(place).with(given.all())
            }
            ExprKind::Device { value, .. } => {
                if let Some(x) = value {
                    let flow = self.expr(x).all().join(self.total());
                    self.put(flow, &Sink::nobodys(), x.span, "a register");
                }
                self.known.varies = true;
                Val::default()
            }
        }
    }

    /// `x`, where `on` decides that it is this one and `known` holds.
    fn value_where(&mut self, on: Flow, known: &[Fact], x: &'p Expr) -> Option<Val> {
        let v = self.when(on.clone(), known, |w| w.expr(x));
        let flow = self.leaving(&self.stand.facts, v.flow.clone().join(on));
        Some(Val { flow, ..v })
    }

    /// `x`, what decides whether it fails, and what is known where it does not: nothing behind it hangs on that.
    fn caught(&mut self, x: &'p Expr) -> (Val, Flow, Facts) {
        let facts = self.stand.facts.clone();
        let (v, failed) = self.handled(|w| w.expr(x));
        self.stand.is_gone = false;
        (v, failed, std::mem::replace(&mut self.stand.facts, facts))
    }

    fn or_else(&mut self, e: &'p Expr, value: &'p Expr, fallback: &'p Expr) -> Val {
        let (v, mut on, facts) = self.caught(value);
        let unwraps = self.pass.typed.else_kind(e) == Some(ElseKind::Unwrap);
        if unwraps || self.pass.typed.else_kind(e) == Some(ElseKind::FirstSome) {
            on.add(v.all());
        }
        let under = on.clone();
        let there: Way<'_, Self> = Box::new(|w| {
            w.stand.facts = facts;
            let v = if unwraps { w.inside(&v) } else { v };
            let flow = w.leaving(&w.stand.facts, v.flow.clone());
            Some(Val { flow, ..v })
        });
        let other: Way<'_, Self> = Box::new(|w| w.value_where(under, &[], fallback));
        self.one_of([there, other]).unwrap_or_default().with(on)
    }

    fn with(&mut self, recv: &'p Expr, fields: &'p [(Name, Expr)]) -> Val {
        let of = self.expr(recv);
        let mut out = Val::of(of.all());
        let record = match self.pass.typed.ty(recv) {
            Some(Type::Named(t, _)) => Some(*t),
            _ => None,
        };
        let names = record.map(|t| self.fields_of(t)).unwrap_or_default();
        for (i, name) in (0..).zip(&names) {
            if let Some(t) = record
                && !fields.iter().any(|(n, _)| n == *name)
                && let Some(term) = self.field(&of, t, i)
            {
                out.fields.insert(i, term);
            }
        }
        for (name, x) in fields {
            let v = self.expr(x);
            let i = (0..).zip(&names).find(|(_, n)| **n == name).map(|(i, _)| i);
            if let Some(ty) = record.zip(i).and_then(|(ty, i)| held::field(self.pass.p, ty, i)) {
                self.enters(&v, ty, x.span);
            }
            if let (Some(i), Some(term)) = (i, &v.term) {
                out.fields.insert(i, term.clone());
            }
            out.flow.add(v.all());
        }
        out
    }

    fn binary(&mut self, e: &'p Expr, op: BinOp, l: &'p Expr, r: &'p Expr) -> Val {
        let a = self.expr(l);
        let then = match op {
            BinOp::And | BinOp::Implies => a.truths.yes.clone(),
            BinOp::Or => a.truths.no.clone(),
            _ => {
                let flow = a.all().join(self.expr(r).all());
                if self.may_have_no_answer(e, op, r) {
                    // No quotient is a failure, no power is a mistake.
                    self.stop(flow.clone(), e.span, "whether there is an answer");
                    self.halt(flow.clone(), e.span, "whether there is an answer");
                }
                return Val::of(flow);
            }
        };
        // The second is asked only where the first leaves it open.
        let facts = self.stand.facts.clone();
        then.iter().for_each(|f| self.stand.facts.learn(f));
        let is_gone = self.stand.is_gone;
        let b = self.beneath(a.all(), |w| w.expr(r));
        let mut flow = self.settled(b.all());
        (self.stand.facts, self.stand.is_gone) = (facts, is_gone);
        flow.add(a.all());
        let joined = |x: &[Fact], y: &[Fact]| -> Vec<Fact> { x.iter().chain(y).cloned().collect() };
        let shared = |x: &[Fact], y: &[Fact]| -> Vec<Fact> { x.iter().filter(|f| y.contains(f)).cloned().collect() };
        let (a, b) = (&a.truths, &b.truths);
        let truths = match op {
            BinOp::And => Truths { yes: joined(&a.yes, &b.yes), no: shared(&a.no, &b.no) },
            BinOp::Or => Truths { yes: shared(&a.yes, &b.yes), no: joined(&a.no, &b.no) },
            _ => Truths { yes: shared(&a.no, &b.yes), no: joined(&a.yes, &b.no) },
        };
        self.asked(flow, truths)
    }

    /// Whether `e`, some `l op r`, fails for some numbers: there is no quotient by 0, no power or shift by less than nothing,
    /// no `Float` beyond the largest and no day behind the last.
    fn may_have_no_answer(&self, e: &Expr, op: BinOp, r: &Expr) -> bool {
        let typed = self.pass.typed;
        let is_small = |n: i128| (0..8).contains(&n);
        match op {
            BinOp::Div | BinOp::Mod if !typed.divides(e) => true,
            BinOp::Pow | BinOp::Shl | BinOp::Shr if !matches!(r.kind, ExprKind::Int(n) if is_small(n)) => true,
            _ => is_a_float(typed.ty(e)) || matches!(typed.ty(e), Some(Type::Date)),
        }
    }

    /// A condition made of `flow`: of nobody else's rows where it is one thing for all of them.
    fn asked(&self, flow: Flow, truths: Truths) -> Val {
        let facts = &self.stand.facts;
        let flow = facts.narrowed(facts.narrowed(flow, &truths.yes), &truths.no);
        Val { truths: Rc::new(truths), ..Val::of(flow) }
    }

    fn compare(&mut self, first: &'p Expr, rest: &'p [(CmpOp, Expr)]) -> Val {
        let mut left = self.expr(first);
        let (mut flow, mut truths) = (left.all(), Truths::default());
        let (under, mut facts) = (self.under.clone(), None);
        for (op, x) in rest {
            // `id in Task` asks for one row, and not for the others.
            let one = match &x.kind {
                ExprKind::State(s) if *op == CmpOp::In => Some(*s),
                _ => None,
            };
            let one = one.filter(|s| matches!(self.pass.states[s.index()], Holds::Rows(_)));
            let right = match one {
                Some(s) => Val { term: Some(self.those_in(s)), ..Val::of(self.entry(s, &left, first.span).all()) },
                None => self.expr(x),
            };
            flow.add(right.all());
            if let (Some(a), Some(b)) = (left.term.clone(), right.term.clone()) {
                match op {
                    CmpOp::Eq => truths.yes.push(Fact::Same(a, b)),
                    CmpOp::Ne if rest.len() == 1 => truths.no.push(Fact::Same(a, b)),
                    CmpOp::In => truths.yes.push(Fact::Within(a, b)),
                    _ => {}
                }
            }
            left = right;
            // What comes behind is looked at only where it held so far.
            facts.get_or_insert_with(|| self.stand.facts.clone());
            self.under.add(flow.clone());
        }
        self.under = under;
        self.stand.facts = facts.unwrap_or_else(|| self.stand.facts.clone());
        self.asked(flow, truths)
    }

    /// The body of `l`, where its parameters are `args`.
    pub(super) fn lambda(&mut self, l: LambdaId, args: Vec<Val>) -> Val {
        let l = self.pass.p.lambda(l);
        // Nobody knows that it is called at all.
        let (mark, is_gone, facts) = (self.stand.env.len(), self.stand.is_gone, self.stand.facts.clone());
        self.stand.env.extend(l.params.iter().map(|n| n.as_str()).zip(args));
        let out = match &l.body {
            LambdaBody::Expr(x) => self.expr(x),
            LambdaBody::Block(b) => {
                // Its `return` is its own, also where the lambda is the whole body.
                self.gives.push(None);
                let out = self.value_of(b);
                self.gives.pop();
                out
            }
        };
        self.stand.env.truncate(mark);
        (self.stand.is_gone, self.stand.facts) = (is_gone, facts);
        out
    }
}

/// Whether it is a `Float`, with a unit or without.
pub(super) fn is_a_float(ty: Option<&Type>) -> bool {
    matches!(ty, Some(Type::Float(_)))
}
