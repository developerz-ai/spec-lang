//! Expressions. Every form of the LIR has an arm: one that another team adds does not compile here until somebody says
//! what it is, or that nobody knows.

use super::pattern::Of;
use super::prim::is_word;
use super::{CORE_CALLS, Encoder, Flow, Fun, Gone, Left, Local, Meaning, NotSeen, R, Sv, lost};
use crate::claim::{End, Kind};
use crate::term::Terms;
use spec_lang_ir::{ERR_TAG, NONE_TAG, OK_TAG, SOME_TAG};
use spec_lang_lir::node::*;
use spec_lang_lir::{DTy, LTy, TypeDef};
use spec_lang_proof::TermId;
use spec_lang_syntax::Span;
use std::rc::Rc;

impl<'l> Encoder<'l> {
    pub(super) fn expr(&mut self, fl: &mut Flow<'l>, e: &'l Expr) -> R<Sv<'l>> {
        if fl.live == Terms::FALSE {
            return Ok(Sv::Dead);
        }
        self.room(e.span)?;
        for way in self.entered.drain(..) {
            self.ways[way].runs = Some(e.span);
            let made_for = self.lir.vias.get(usize::from(e.via.0)).and_then(|all| all.last());
            self.ways[way].refuses =
                matches!(e.kind, ExprKind::Fail { .. }) && made_for.is_some_and(|name| name == "access");
        }
        let around = (self.now.replace(e.span), std::mem::replace(&mut self.live, fl.live));
        let (path, under, calls) = (self.path.len(), self.under.len(), self.calls.len());
        let (handled, own, caller) = (self.handled, self.own, self.caller);
        let v = match self.expr_kind(fl, e) {
            Err(Gone::Lost { span, what }) if self.asked.is_none() => {
                (self.handled, self.own, self.caller) = (handled, own, caller);
                self.path.truncate(path);
                self.under.truncate(under);
                self.calls.truncate(calls);
                (self.now, self.live) = (Some(e.span), fl.live);
                self.not_known(fl, e, span, what)
            }
            r => r,
        };
        (self.now, self.live) = around;
        v
    }

    /// What `e` leaves behind when nobody knows what it does: any value of its type or any failure, and anything in the
    /// places it may write.
    fn not_known(&mut self, fl: &mut Flow<'l>, e: &'l Expr, span: Option<Span>, what: String) -> R<Sv<'l>> {
        self.hide(span.or(Some(e.span)), || what.clone());
        self.not_seen(span.or(Some(e.span)), what);
        let written = self.written(&[e.into()]);
        self.forget(fl, &written)?;
        self.may_fail(fl, self.facts.expr(e).can_fail())?;
        if matches!(e.ty, LTy::Func(..)) { Ok(Sv::SomeFun) } else { self.unknown_of(&e.ty).map(Sv::T) }
    }

    /// A run may be stopped here without an entry that says so.
    pub(crate) fn hide(&mut self, span: Option<Span>, what: impl FnOnce() -> String) {
        self.hidden += 1;
        self.first_hidden.get_or_insert_with(|| NotSeen { span, what: what() });
    }

    pub(super) fn not_seen(&mut self, span: Option<Span>, what: String) {
        if self.own && self.asked.is_none() {
            self.not_seen.push(NotSeen { span, what });
        }
    }

    /// Here it may have failed, with any error, if it `can`.
    pub(super) fn may_fail(&mut self, fl: &mut Flow<'l>, can: bool) -> R<()> {
        let fine = self.unknown(spec_lang_proof::Bank::BOOL)?;
        let failure = self.unknown(self.sorts.failure)?;
        self.leave_unless(fl, fine, failure, can)
    }

    /// The value of `e` as a term; `None` where nothing goes on after it.
    pub(super) fn value(&mut self, fl: &mut Flow<'l>, e: &'l Expr) -> R<Option<TermId>> {
        let v = self.expr(fl, e)?;
        if fl.live == Terms::FALSE || matches!(v, Sv::Dead) { Ok(None) } else { self.term(&v).map(Some) }
    }

    /// The same of several, from left to right.
    pub(super) fn values(&mut self, fl: &mut Flow<'l>, es: &'l [Expr]) -> R<Option<Vec<TermId>>> {
        let mut out = Vec::with_capacity(es.len());
        for e in es {
            let Some(t) = self.value(fl, e)? else { return Ok(None) };
            out.push(t);
        }
        Ok(Some(out))
    }

    /// Arguments as they are given, absent ones too; `None` where nothing goes on after them.
    fn given(&mut self, fl: &mut Flow<'l>, es: &'l [Option<Expr>]) -> R<Option<Vec<Option<Sv<'l>>>>> {
        let mut out = Vec::with_capacity(es.len());
        for e in es {
            out.push(match e {
                Some(e) => Some(self.expr(fl, e)?),
                None => None,
            });
            if fl.live == Terms::FALSE {
                return Ok(None);
            }
        }
        Ok(Some(out))
    }

    /// `then` in a branch that is taken when `when` holds, and `otherwise` in the other. `by`: the text that decides it,
    /// where there is one.
    pub(super) fn choose(
        &mut self,
        fl: &mut Flow<'l>,
        (when, by): (TermId, Option<Span>),
        then: impl FnOnce(&mut Self, &mut Flow<'l>) -> R<Sv<'l>>,
        otherwise: impl FnOnce(&mut Self, &mut Flow<'l>) -> R<Sv<'l>>,
    ) -> R<Sv<'l>> {
        let around = self.decided;
        self.decided = by.or(around);
        let value = self.either(fl, when, then, otherwise);
        self.decided = around;
        value
    }

    fn either(
        &mut self,
        fl: &mut Flow<'l>,
        when: TermId,
        then: impl FnOnce(&mut Self, &mut Flow<'l>) -> R<Sv<'l>>,
        otherwise: impl FnOnce(&mut Self, &mut Flow<'l>) -> R<Sv<'l>>,
    ) -> R<Sv<'l>> {
        let mut a = self.enter(fl, when)?;
        let x = then(self, &mut a)?;
        self.exit(fl, &mut a)?;
        let not = self.terms.not(when)?;
        let mut b = self.enter(fl, not)?;
        let y = otherwise(self, &mut b)?;
        self.exit(fl, &mut b)?;
        let value = self.pick(when, (a.live, x), (b.live, y))?;
        self.join(fl, when, a, b)?;
        Ok(value)
    }

    fn expr_kind(&mut self, fl: &mut Flow<'l>, e: &'l Expr) -> R<Sv<'l>> {
        let span = e.span;
        let t = |t: TermId| Ok(Sv::T(t));
        match &e.kind {
            ExprKind::Unit => t(self.sorts.unit),
            ExprKind::Bool(b) => t(self.terms.truth(*b)),
            // Of a machine word too: the typer lets none stand that does not fit.
            ExprKind::Int(n) => t(self.terms.int(*n)?),
            ExprKind::Text(s) => t(self.sorts.literal(&mut self.terms, s)?),
            ExprKind::Float(_) => lost(span, "a number with a point"),
            ExprKind::Bytes(_) => lost(span, "bytes"),
            ExprKind::Interp(parts) => self.interp(fl, parts),
            ExprKind::Local(name) => match fl.locals.iter().rev().find(|l| *l.name == **name) {
                Some(l) => Ok(l.value.clone()),
                None => lost(span, format!("`{name}`, which has no value here")),
            },
            ExprKind::Const(c) => t(self.constant(*c, span)?),
            ExprKind::State(s) => match fl.world.get(s.index()) {
                Some(&v) => t(v),
                None => lost(span, "a state read where there is no world"),
            },
            ExprKind::Variant { tag, .. } => {
                let con = self.sorts.con(&mut self.terms, &e.ty, *tag)?;
                t(self.terms.con(con, &[])?)
            }
            ExprKind::Some(x) => {
                let Some(x) = self.value(fl, x)? else { return Ok(Sv::Dead) };
                let con = self.sorts.con(&mut self.terms, &e.ty, SOME_TAG)?;
                t(self.terms.con(con, &[x])?)
            }
            ExprKind::None => {
                let con = self.sorts.con(&mut self.terms, &e.ty, NONE_TAG)?;
                t(self.terms.con(con, &[])?)
            }
            ExprKind::Construct { ty, tag, args } => {
                let Some(given) = self.given(fl, args)? else { return Ok(Sv::Dead) };
                let decl = self.lir.ty(*ty);
                let (fields, name) = match (&decl.def, tag) {
                    (TypeDef::Record { fields }, None) => (fields, &decl.info.name),
                    (TypeDef::Sum { variants }, Some(tag)) => match variants.get(*tag as usize) {
                        Some(v) => (&v.fields, &v.name),
                        None => return lost(span, "a variant that is not there"),
                    },
                    _ => return lost(span, "a constructor of no record and no sum"),
                };
                let mut out = Vec::with_capacity(fields.len());
                for (f, v) in fields.iter().zip(given) {
                    let v = match (v, &f.default) {
                        (Some(v), _) => self.term(&v)?,
                        (None, Some(d)) => {
                            let around = std::mem::take(&mut fl.locals);
                            let v = self.value(fl, d);
                            fl.locals = around;
                            match v? {
                                Some(v) => v,
                                None => return Ok(Sv::Dead),
                            }
                        }
                        (None, None) => return lost(span, "a field without a value"),
                    };
                    let end = End::Stop { code: "E-CLAIM", span, says: format!("field `{}`: ", f.name) };
                    self.owed(fl, v, &f.check, span, end, &format!("{name}.{}", f.name))?;
                    out.push(v);
                }
                let con = self.sorts.con(&mut self.terms, &LTy::Named(*ty), tag.unwrap_or(0))?;
                t(self.terms.con(con, &out)?)
            }
            ExprKind::CallFn { func, args } => {
                let Some(given) = self.given(fl, args)? else { return Ok(Sv::Dead) };
                self.call_fn(fl, *func, given, span)
            }
            ExprKind::CallRule { rule, args } => {
                let Some(given) = self.given(fl, args)? else { return Ok(Sv::Dead) };
                self.call_rule(fl, *rule, given, span)
            }
            ExprKind::Effect { handler, op, name, args } => {
                let Some(given) = self.values(fl, args)? else { return Ok(Sv::Dead) };
                let params = self.lir.handler(*handler).ops.get(*op as usize).and_then(|o| o.params.as_ref());
                for (p, v) in params.into_iter().flatten().zip(given) {
                    let says = format!("argument `{}` of `{name}`: ", p.name);
                    let end = End::Stop { code: "E-CLAIM", span, says };
                    self.owed(fl, v, &p.check, span, end, &format!("arg:{name}.{}", p.name))?;
                }
                // Whoever answers for the handler may say no.
                self.hide(Some(span), || format!("what the handler of `{name}` gives"));
                self.may_fail(fl, self.facts.expr(e).can_fail())?;
                t(self.unknown_of(&e.ty)?)
            }
            ExprKind::EffectRead { .. } => {
                self.hide(Some(span), || "what a handler gives".into());
                self.may_fail(fl, self.facts.expr(e).can_fail())?;
                t(self.unknown_of(&e.ty)?)
            }
            ExprKind::Prim { op, args, .. } => self.prim(fl, *op, args, e),
            ExprKind::Lambda(l) => {
                let mut captured = Vec::with_capacity(l.captures.len());
                for (name, _) in &l.captures {
                    match fl.locals.iter().rev().find(|x| *x.name == **name) {
                        Some(x) => captured.push(x.clone()),
                        None => return lost(span, format!("`{name}`, which has no value here")),
                    }
                }
                Ok(Sv::Fun(Rc::new(Fun { lambda: l, captured })))
            }
            ExprKind::CallLambda { callee, args } => {
                let f = self.expr(fl, callee)?;
                let mut given = Vec::with_capacity(args.len());
                for a in args {
                    given.push(self.expr(fl, a)?);
                }
                if fl.live == Terms::FALSE { Ok(Sv::Dead) } else { self.apply(fl, &f, given, span) }
            }
            ExprKind::Field { recv, ty, index, .. } => {
                let Some(v) = self.value(fl, recv)? else { return Ok(Sv::Dead) };
                let con = self.sorts.con(&mut self.terms, &LTy::Named(*ty), 0)?;
                let part = self.terms.sel(con, *index, v)?;
                self.opens(part, &e.ty)?;
                t(part)
            }
            ExprKind::VariantField { recv, ty, name, by_tag } => {
                let Some(v) = self.value(fl, recv)? else { return Ok(Sv::Dead) };
                let whole = LTy::Named(*ty);
                let mut has = Vec::new();
                let mut part = None;
                for (tag, index) in (0..).zip(by_tag) {
                    let Some(index) = index else { continue };
                    let con = self.sorts.con(&mut self.terms, &whole, tag)?;
                    let (is, x) = (self.terms.is(con, v)?, self.terms.sel(con, *index, v)?);
                    has.push(is);
                    part = Some(match part {
                        None => x,
                        Some(other) => self.terms.ite(is, x, other)?,
                    });
                }
                let Some(part) = part else { return lost(span, format!("`{name}`, which no variant has")) };
                let there = self.terms.or(&has)?;
                let end = End::Stop { code: "E-TYPE-MISMATCH", span, says: "this variant has no".into() };
                self.claim(fl, there, Kind::Arm, span, end, &format!("part:{name}"))?;
                self.opens(part, &e.ty)?;
                t(part)
            }
            ExprKind::WorldState { recv, state } => match self.expr(fl, recv)? {
                Sv::World(w) => t(self.state_of(&w, *state)?),
                Sv::Dead => Ok(Sv::Dead),
                _ => lost(span, "a world as a value"),
            },
            ExprKind::EventArg { recv, name, by_rule } => {
                let call = match self.expr(fl, recv)? {
                    Sv::Event(call) => call,
                    Sv::Dead => return Ok(Sv::Dead),
                    _ => return lost(span, "a call as a value"),
                };
                let index = by_rule.iter().find(|(r, _)| *r == call.rule).and_then(|(_, index)| *index);
                match index.and_then(|i| call.args.get(i as usize)) {
                    Some(&arg) => {
                        self.opens(arg, &e.ty)?;
                        t(arg)
                    }
                    None => {
                        let end = End::Stop { code: "E-TYPE-MISMATCH", span, says: String::new() };
                        self.claim(fl, Terms::FALSE, Kind::Arm, span, end, &format!("part:{name}"))?;
                        fl.live = Terms::FALSE;
                        Ok(Sv::Dead)
                    }
                }
            }
            ExprKind::With { recv, ty, changes } => {
                let Some(r) = self.value(fl, recv)? else { return Ok(Sv::Dead) };
                let mut vals = Vec::new();
                for (i, x) in changes {
                    let Some(v) = self.value(fl, x)? else { return Ok(Sv::Dead) };
                    vals.push((*i, v));
                }
                let decl = self.lir.ty(*ty);
                let TypeDef::Record { fields } = &decl.def else { return lost(span, "`.with` of no record") };
                let con = self.sorts.con(&mut self.terms, &LTy::Named(*ty), 0)?;
                let mut parts = Vec::with_capacity(fields.len());
                for i in 0..u32::try_from(fields.len()).unwrap_or(0) {
                    parts.push(self.terms.sel(con, i, r)?);
                }
                for (i, v) in vals {
                    let f = &fields[i as usize];
                    let end = End::Stop { code: "E-CLAIM", span, says: format!("field `{}`: ", f.name) };
                    self.owed(fl, v, &f.check, span, end, &format!("{}.{}", decl.info.name, f.name))?;
                    parts[i as usize] = v;
                }
                t(self.terms.con(con, &parts)?)
            }
            ExprKind::Is { value, pat } => {
                let v = self.expr(fl, value)?;
                if fl.live == Terms::FALSE {
                    return Ok(Sv::Dead);
                }
                let of = self.looked_at(&v, &value.ty)?;
                let mark = fl.locals.len();
                let r = self.matches(fl, &of, pat);
                fl.locals.truncate(mark);
                t(r?.0)
            }
            ExprKind::If { cond, then, els } => {
                let Some(c) = self.value(fl, cond)? else { return Ok(Sv::Dead) };
                self.choose(fl, (c, Some(cond.span)), |s, fl| s.expr(fl, then), |s, fl| s.expr(fl, els))
            }
            ExprKind::Logic { op, left, right } => {
                let Some(l) = self.value(fl, left)? else { return Ok(Sv::Dead) };
                let (when, decided) = match op {
                    Logic::And => (l, Terms::FALSE),
                    Logic::Or => (self.terms.not(l)?, Terms::TRUE),
                    Logic::Implies => (l, Terms::TRUE),
                };
                self.choose(fl, (when, Some(left.span)), |s, fl| s.expr(fl, right), |_, _| Ok(Sv::T(decided)))
            }
            ExprKind::Compare { first, links } => {
                let left = self.expr(fl, first)?;
                if fl.live == Terms::FALSE { Ok(Sv::Dead) } else { self.links(fl, left, &first.ty, links) }
            }
            ExprKind::Else { value, fallback, unwrap } => self.or_else(fl, value, fallback, *unwrap),
            ExprKind::Fail { name, args, .. } => {
                let Some(data) = self.values(fl, args)? else { return Ok(Sv::Dead) };
                let types: Vec<LTy> = args.iter().map(|a| a.ty.clone()).collect();
                let failure = self.sorts.failure(&mut self.terms, name, &types, &data)?;
                self.leave_unless(fl, Terms::FALSE, failure, true)?;
                Ok(Sv::Dead)
            }
            ExprKind::TryCall(call) => {
                let mut inner = self.enter(fl, Terms::TRUE)?;
                self.handled += 1;
                let v = self.value(&mut inner, call)?;
                self.handled -= 1;
                let failed = self.failed(fl, &mut inner)?;
                let ok = self.sorts.con(&mut self.terms, &e.ty, OK_TAG)?;
                let err = self.sorts.con(&mut self.terms, &e.ty, ERR_TAG)?;
                let v = match v {
                    Some(v) => Sv::T(self.terms.con(ok, &[v])?),
                    None => Sv::Dead,
                };
                self.join_failed(fl, inner, failed, v, |s, _, failure| {
                    let failure = s.term(&failure)?;
                    Ok(Sv::T(s.terms.con(err, &[failure])?))
                })
            }
            ExprKind::Match { scrutinee, arms } => {
                let v = self.expr(fl, scrutinee)?;
                if fl.live == Terms::FALSE {
                    return Ok(Sv::Dead);
                }
                let of = self.looked_at(&v, &scrutinee.ty)?;
                self.arms(fl, &of, arms, span)
            }
            ExprKind::Block(b) => self.block(fl, b),
            // Who asks for an answer gets none.
            ExprKind::Hole(_) if self.asked.is_some() => lost(span, "a `?hole`"),
            ExprKind::Hole(name) => {
                // A run ends here, and nobody knows what will be claimed.
                let within = self.calls.last().map_or(&self.decl, |c| self.name_of(*c));
                self.holes.push((self.log.len(), format!("{within}?{name}")));
                self.not_seen(Some(span), "a `?hole`".into());
                fl.live = Terms::FALSE;
                Ok(Sv::Dead)
            }
            ExprKind::Tuple(xs) => {
                let Some(xs) = self.values(fl, xs)? else { return Ok(Sv::Dead) };
                let con = self.sorts.con(&mut self.terms, &e.ty, 0)?;
                t(self.terms.con(con, &xs)?)
            }
            ExprKind::List(xs) => {
                let Some(xs) = self.values(fl, xs)? else { return Ok(Sv::Dead) };
                let sort = self.sorts.sort(&mut self.terms, &e.ty)?;
                let mut list = self.terms.empty(sort)?;
                for x in xs {
                    list = self.terms.push(list, x)?;
                }
                t(list)
            }
            ExprKind::SetOf(xs) => {
                let Some(xs) = self.values(fl, xs)? else { return Ok(Sv::Dead) };
                let sort = self.sorts.sort(&mut self.terms, &e.ty)?;
                let mut set = self.terms.empty(sort)?;
                for x in xs {
                    set = self.terms.store(set, x, self.sorts.unit)?;
                }
                t(set)
            }
            ExprKind::MapOf(pairs) => {
                let sort = self.sorts.sort(&mut self.terms, &e.ty)?;
                let mut map = self.terms.empty(sort)?;
                for (k, v) in pairs {
                    let Some(k) = self.value(fl, k)? else { return Ok(Sv::Dead) };
                    let Some(v) = self.value(fl, v)? else { return Ok(Sv::Dead) };
                    map = self.terms.store(map, k, v)?;
                }
                t(map)
            }
            ExprKind::Range { lo, hi, inclusive } => {
                let Some(lo) = self.value(fl, lo)? else { return Ok(Sv::Dead) };
                let Some(hi) = self.value(fl, hi)? else { return Ok(Sv::Dead) };
                let con = self.sorts.con(&mut self.terms, &e.ty, 0)?;
                let inclusive = self.terms.truth(*inclusive);
                t(self.terms.con(con, &[lo, hi, inclusive])?)
            }
            ExprKind::Cast(x) if e.ty == LTy::Date && x.ty != LTy::Date => {
                let Some(days) = self.value(fl, x)? else { return Ok(Sv::Dead) };
                let there = self.conform(days, &DTy::Date)?;
                let end = End::Stop { code: "E-CLAIM", span, says: "the calendar has no such day".into() };
                self.claim(fl, there, Kind::Type, span, end, "date")?;
                t(days)
            }
            // The number or the text stays what it is.
            ExprKind::Cast(x) => match (x.ty.bare(), e.ty.bare()) {
                (LTy::Int, LTy::Int) | (LTy::Text, LTy::Text) if !is_word(&e.ty) => self.expr(fl, x),
                _ => lost(span, "a number under another type"),
            },
            ExprKind::Project { value, path } => {
                let Some(v) = self.value(fl, value)? else { return Ok(Sv::Dead) };
                let (part, ty, there) = self.part(v, &value.ty, path, span)?;
                let end = End::Stop { code: "E-TYPE-MISMATCH", span, says: "a part that this value".into() };
                self.claim(fl, there, Kind::Arm, span, end, "part")?;
                self.opens(part, &ty)?;
                t(part)
            }
            ExprKind::Emit { .. } => lost(span, "an event sent"),
            ExprKind::Start { .. } => lost(span, "a task started"),
            ExprKind::Step { .. }
            | ExprKind::Await { .. }
            | ExprKind::Look { .. }
            | ExprKind::All { .. }
            | ExprKind::Race { .. } => lost(span, "a step of a task"),
            ExprKind::Engine { .. } => lost(span, CORE_CALLS),
            ExprKind::Liveness { .. } => lost(span, "what a trace comes to"),
            ExprKind::ToData(_) | ExprKind::FromData { .. } => lost(span, "a value of any type"),
            ExprKind::Iter { .. } => lost(span, "a chain made one pass"),
        }
    }

    /// `a < b <= c`: each right side runs only while every link before held.
    fn links(
        &mut self,
        fl: &mut Flow<'l>,
        left: Sv<'l>,
        ty: &LTy,
        links: &'l [(spec_lang_lir::Prim, Expr)],
    ) -> R<Sv<'l>> {
        let Some(((op, x), rest)) = links.split_first() else { return Ok(Sv::T(Terms::TRUE)) };
        let v = self.expr(fl, x)?;
        if fl.live == Terms::FALSE {
            return Ok(Sv::Dead);
        }
        let held = if op.is_containment() {
            self.apply_prim(fl, *op, vec![v.clone(), left], &[x.ty.clone(), ty.clone()], &LTy::Bool, x.span)?
        } else {
            self.apply_prim(fl, *op, vec![left, v.clone()], &[ty.clone(), x.ty.clone()], &LTy::Bool, x.span)?
        };
        if rest.is_empty() || fl.live == Terms::FALSE {
            return Ok(held);
        }
        let held = self.term(&held)?;
        self.choose(fl, (held, Some(x.span)), |s, fl| s.links(fl, v, &x.ty, rest), |_, _| Ok(Sv::T(Terms::FALSE)))
    }

    fn or_else(&mut self, fl: &mut Flow<'l>, value: &'l Expr, fallback: &'l Expr, unwrap: bool) -> R<Sv<'l>> {
        let mut inner = self.enter(fl, Terms::TRUE)?;
        self.handled += 1;
        let mut v = self.expr(&mut inner, value)?;
        self.handled -= 1;
        if unwrap && inner.live != Terms::FALSE && matches!(value.ty, LTy::Option(_)) {
            // `none` gives the fallback as a failure does.
            let option = self.term(&v)?;
            let some = self.sorts.con(&mut self.terms, &value.ty, SOME_TAG)?;
            let missing = self.sorts.failure(&mut self.terms, "Missing", &[], &[])?;
            let there = self.terms.is(some, option)?;
            self.leave_unless(&mut inner, there, missing, true)?;
            v = Sv::T(self.terms.sel(some, 0, option)?);
        }
        let failed = self.failed(fl, &mut inner)?;
        self.join_failed(fl, inner, failed, v, |s, fl, _| s.expr(fl, fallback))
    }

    /// Leaves the branch `inner` with its failures caught: when it failed, the failure, and what that left.
    fn failed(&mut self, fl: &mut Flow<'l>, inner: &mut Flow<'l>) -> R<Option<super::Ended<'l>>> {
        let caught = std::mem::take(&mut inner.fails);
        let caught = self.gather(caught)?;
        self.exit(fl, inner)?;
        Ok(caught)
    }

    /// Goes on after a value that may have failed: `handler` runs in the branch where it did, over what was left there.
    fn join_failed(
        &mut self,
        fl: &mut Flow<'l>,
        inner: Flow<'l>,
        failed: Option<super::Ended<'l>>,
        value: Sv<'l>,
        handler: impl FnOnce(&mut Self, &mut Flow<'l>, Sv<'l>) -> R<Sv<'l>>,
    ) -> R<Sv<'l>> {
        let Some((when, failure, locals, world)) = failed else {
            (fl.locals, fl.world) = (inner.locals, inner.world);
            fl.live = self.terms.and(&[fl.live, inner.live])?;
            return Ok(value);
        };
        let mut other = self.enter(fl, when)?;
        (other.locals, other.world) = (locals, world);
        let handled = handler(self, &mut other, failure)?;
        self.exit(fl, &mut other)?;
        // It has a value where it did not fail: a run that did neither was stopped.
        let fine = self.terms.not(when)?;
        let v = self.pick(fine, (inner.live, value), (other.live, handled))?;
        let inner = Flow { live: if inner.live == Terms::FALSE { Terms::FALSE } else { Terms::TRUE }, ..inner };
        self.join(fl, fine, inner, other)?;
        Ok(v)
    }

    fn arms(&mut self, fl: &mut Flow<'l>, of: &Of, arms: &'l [Arm], span: Span) -> R<Sv<'l>> {
        let Some((arm, rest)) = arms.split_first() else {
            let end = End::Stop { code: "E-RUNTIME", span, says: "no arm matches".into() };
            self.claim(fl, Terms::FALSE, Kind::Arm, span, end, "match")?;
            fl.live = Terms::FALSE;
            return Ok(Sv::Dead);
        };
        let mark = fl.locals.len();
        let (hit, bound) = self.matches(fl, of, &arm.pat)?;
        fl.locals.truncate(mark);
        self.choose(
            fl,
            (hit, None),
            |s, fl| {
                fl.locals.extend(bound);
                let r = s.expr(fl, &arm.value);
                fl.locals.truncate(mark);
                r
            },
            |s, fl| if fl.live == Terms::FALSE { Ok(Sv::Dead) } else { s.arms(fl, of, rest, span) },
        )
    }

    /// A block as a value: what it returns, or `()`.
    pub(super) fn block(&mut self, fl: &mut Flow<'l>, b: &'l Block) -> R<Sv<'l>> {
        let mark = fl.locals.len();
        let mut inner = self.enter(fl, Terms::TRUE)?;
        self.stmts(&mut inner, &b.stmts)?;
        let mut ways = std::mem::take(&mut inner.returns);
        self.exit(fl, &mut inner)?;
        if inner.live != Terms::FALSE {
            let value = Sv::T(self.sorts.unit);
            ways.push(Left { when: inner.live, value, locals: inner.locals, world: inner.world });
        }
        let Some((live, value, mut locals, world)) = self.gather(ways)? else {
            fl.live = Terms::FALSE;
            return Ok(Sv::Dead);
        };
        locals.truncate(mark);
        (fl.locals, fl.world) = (locals, world);
        fl.live = self.terms.and(&[fl.live, live])?;
        Ok(value)
    }

    /// Calls a function value.
    pub(super) fn apply(&mut self, fl: &mut Flow<'l>, f: &Sv<'l>, args: Vec<Sv<'l>>, span: Span) -> R<Sv<'l>> {
        let f = known(f, span)?;
        let lambda = f.lambda;
        let mut locals = f.captured.clone();
        for ((name, _), value) in lambda.params.iter().zip(args) {
            locals.push(Local { name: Rc::from(name.as_str()), value, check: None });
        }
        let around = std::mem::replace(&mut fl.locals, locals);
        let mark = fl.fails.len();
        let r = match &lambda.body {
            LambdaBody::Expr(e) => self.expr(fl, e),
            LambdaBody::Block(b) => self.block(fl, b),
        };
        self.back_out(fl, mark, around);
        r
    }

    /// The end of a function that had locals of its own: whoever handles a failure since `mark` stands outside of it.
    pub(super) fn back_out(&mut self, fl: &mut Flow<'l>, mark: usize, locals: Vec<Local<'l>>) {
        for left in &mut fl.fails[mark..] {
            left.locals = locals.clone();
        }
        fl.locals = locals;
    }

    fn interp(&mut self, fl: &mut Flow<'l>, parts: &'l [Part]) -> R<Sv<'l>> {
        let mut texts = Vec::new();
        for p in parts {
            texts.push(match p {
                Part::Lit(s) => self.sorts.literal(&mut self.terms, s)?,
                Part::Show(x) => {
                    let Some(v) = self.value(fl, x)? else { return Ok(Sv::Dead) };
                    self.shown(v, &x.ty)?
                }
            });
        }
        self.joined(&texts).map(Sv::T)
    }

    /// The text of a value.
    fn shown(&mut self, v: TermId, ty: &LTy) -> R {
        if *ty == LTy::Text {
            return Ok(v);
        }
        let shown = self.means(Meaning::Show(ty.clone()), &[v], self.sorts.text)?;
        self.sized(shown)?;
        Ok(shown)
    }
}

/// The function that is called, where only one can be.
pub(super) fn known<'a, 'l>(f: &'a Sv<'l>, span: Span) -> R<&'a Fun<'l>> {
    match f {
        Sv::Fun(f) => Ok(f),
        _ => lost(span, "a call of one of several functions"),
    }
}
