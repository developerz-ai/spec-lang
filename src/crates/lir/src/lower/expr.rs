//! Expressions.

use super::cond::binds;
use super::instance::is_claimed;
use super::member::items;
use super::number::count;
use super::{Code, R, id32};
use crate::node::*;
use crate::prim::Prim;
use crate::program::Refusal;
use crate::ty::{GenericArg, LTy};
use spec_lang_ir as ir;
use spec_lang_ir::num::Num;
use spec_lang_ir::{BinOp, Callee, CmpOp, EngineOp, ExprKind as K, InterpPart, LambdaBody as IrBody, UnOp};
use spec_lang_syntax::Span;
use spec_lang_types::{ElseKind, Type};

impl<'p> Code<'_, 'p> {
    pub(crate) fn exprs(&mut self, xs: &'p [ir::Expr]) -> R<Vec<Expr>> {
        xs.iter().map(|x| self.expr(x)).collect()
    }

    pub(super) fn boxed(&mut self, x: &'p ir::Expr) -> R<Box<Expr>> {
        self.expr(x).map(Box::new)
    }

    /// The data of a failure, every field given.
    pub(crate) fn failure(&mut self, f: &'p ir::Failure) -> R<Vec<Expr>> {
        let data: Option<Vec<Expr>> = self.args(&f.args)?.into_iter().collect();
        let data = data.ok_or_else(|| self.unsupported(f.error.span, "an error's field that takes its default"))?;
        self.claimed(f, data)
    }

    /// The error of a clause of `@guard`, whose data may read what the clauses `before` it bind.
    pub(super) fn refusal(&mut self, before: &[&'p ir::Guard], f: &'p ir::Failure) -> R<Refusal> {
        let written = f.args.written();
        let args: Option<Vec<&ir::Expr>> = f.args.iter().map(Option::as_ref).collect();
        let args = args.ok_or_else(|| self.unsupported(f.error.span, "an error's field that takes its default"))?;
        if !written.is_sorted() && args.iter().any(|a| self.may_fail(a)) {
            let what = "data of an error that is written in another order than its type has it, and may fail";
            return Err(self.unsupported(f.error.span, what));
        }
        let args = args.into_iter().map(|a| self.behind(before, a, &Self::refused)).collect::<R<Vec<Expr>>>()?;
        Ok(Refusal { name: f.error.name.clone(), ty: f.error.ty, args: self.claimed(f, args)? })
    }

    /// The `data` of an error, each checked against the field that its type declares.
    fn claimed(&mut self, f: &'p ir::Failure, data: Vec<Expr>) -> R<Vec<Expr>> {
        let prog = self.low.prog;
        let Some(ir::TypeDef::Record(fields)) = f.error.ty.map(|t| &prog.ty(t).def) else { return Ok(data) };
        // All of it is there before any of it is checked.
        let claims = fields.iter().position(|field| !plain(&field.ty)).unwrap_or(fields.len());
        if f.args.iter().skip(claims + 1).flatten().any(|a| self.may_fail(a)) {
            let what = "data of an error that may fail, behind data that has a claim";
            return Err(self.unsupported(f.error.span, what));
        }
        let span = f.error.span;
        let checked = data.into_iter().zip(fields).map(|(value, field)| {
            if plain(&field.ty) {
                return value;
            }
            let (name, ty) = (self.name("data"), value.ty.clone());
            let check = Some(self.low.dty(&field.ty));
            let held = StmtKind::Let { name: name.clone(), mutable: false, ty: ty.clone(), check, value };
            let gives = StmtKind::Return(Some(Expr::new(ExprKind::Local(name), ty.clone(), span)));
            let stmts = vec![Stmt::new(held, span), Stmt::new(gives, span)];
            Expr::new(ExprKind::Block(Block { stmts, ty: ty.clone(), span }), ty, span)
        });
        Ok(checked.collect())
    }

    /// `fail` with the error of a clause, for the place where the clause has not held.
    pub(super) fn refused(&mut self, g: &'p ir::Guard) -> R<Expr> {
        let args = self.failure(&g.error)?;
        let kind = ExprKind::Fail { name: g.error.error.name.clone(), ty: g.error.error.ty, args };
        Ok(Expr::new(kind, LTy::Never, g.span))
    }

    pub(crate) fn expr(&mut self, e: &'p ir::Expr) -> R<Expr> {
        let mut x = self.expr_here(e)?;
        if self.low.typed.divides(e) {
            mark_division(&mut x);
        }
        Ok(x)
    }

    fn expr_here(&mut self, e: &'p ir::Expr) -> R<Expr> {
        let span = e.span;
        let prog = self.low.prog;
        let kind = match &e.kind {
            K::Unit => ExprKind::Unit,
            K::Bool(b) => ExprKind::Bool(*b),
            K::Int(n) => self.literal(e, &Num::from(*n))?,
            K::Num(n) => self.literal(e, n)?,
            K::Text(t) => ExprKind::Text(t.clone()),
            K::Lit(ir::Lit::Bytes(bytes)) => ExprKind::Bytes(bytes.clone()),
            K::Lit(ir::Lit::Date(day)) => ExprKind::Int(day.days()),
            K::Lit(ir::Lit::Url(t)) => ExprKind::Text(t.clone()),
            K::Lit(ir::Lit::Regex(pattern)) => {
                let at = prog.patterns.binary_search_by(|p| p.text.cmp(&pattern.text));
                ExprKind::Int(at.unwrap_or_else(|at| at) as i128)
            }
            K::Interp(parts) => {
                let mut out = Vec::new();
                for p in parts {
                    out.push(match p {
                        InterpPart::Lit(s) => Part::Lit(s.clone()),
                        InterpPart::Expr(x) if self.low.typed.ty(x).is_some_and(Type::names_parts) => {
                            return Err(self.unsupported(x.span, "the text of a tuple whose parts have names"));
                        }
                        InterpPart::Expr(x) => Part::Show(self.expr(x)?),
                    });
                }
                ExprKind::Interp(out)
            }
            K::Local(n) => {
                let n = self.stand_in(n).to_string();
                self.local(&n, span)?;
                ExprKind::Local(n)
            }
            K::Old(before) => {
                let held = self.olds.iter().find(|(of, _)| *of == before.id).map(|(_, local)| local.clone());
                let n = held.ok_or_else(|| self.unsupported(span, "`old` outside a `@post`"))?;
                self.local(&n, span)?;
                ExprKind::Local(n)
            }
            K::Const(c) => ExprKind::Const(*c),
            K::State(s) => ExprKind::State(*s),
            K::Variant { ty, tag } if *ty == prog.option_type && *tag == ir::NONE_TAG => ExprKind::None,
            K::Variant { ty, .. } if *ty == prog.option_type || *ty == prog.result_type => {
                return Err(self.unsupported(span, "`Some`, `Ok` or `Err` without its value"));
            }
            K::Variant { tag, .. } => ExprKind::Variant { ty: self.named(e)?, tag: *tag },
            K::Call { targs, .. } if targs.iter().filter_map(ir::TyArg::ty).any(|t| is_claimed(prog, t)) => {
                return Err(self.unsupported(span, "a type argument with a claim"));
            }
            K::Call { callee, args, .. } => {
                if let Some(call) = self.lending_expr(e)? {
                    return Ok(call);
                }
                return self.as_written(|t| Ok(Expr::new(t.call(e, *callee, args)?, t.ty(e)?, span)));
            }
            K::Borrow { mutable: false, place } => {
                let place = self.place(place)?;
                return self.read(&place, span);
            }
            K::Take { name, how: ir::Take::Move } => {
                let n = self.stand_in(name).to_string();
                self.local(&n, span)?;
                ExprKind::Local(n)
            }
            K::Take { name, how: ir::Take::Consume(ty) } => return self.end(name, *ty, span),
            K::Mint { ty, value } => return self.mint(*ty, value, span),
            K::LiveValues { world, ty } => return self.live(world, *ty, span),
            K::CallValue { callee, args } => {
                ExprKind::CallLambda { callee: self.boxed(callee)?, args: self.exprs(args)? }
            }
            K::Method { recv, name, args } => return self.as_written(|t| t.method(e, recv, name, args)),
            K::Prop { recv, name } => return self.prop(e, recv, name),
            K::Index { recv, key } => {
                let of = self.receiver(recv)?;
                let key = self.expr(key)?;
                let (op, key) = match of.ty {
                    LTy::List(_) => (Prim::ListIndex, count(key)),
                    LTy::Array(..) => (Prim::ArrayIndex, count(key)),
                    LTy::Bytes => (Prim::BytesIndex, count(key)),
                    _ => (Prim::MapIndex, key),
                };
                ExprKind::Prim { op, args: vec![of, key], fits: false, divides: false }
            }
            K::With { recv, fields } => self.with(recv, fields, span)?,
            // Nothing reads its names, unless its own pattern does.
            K::Is { .. } if binds(e) => {
                let answer = |b| Expr::new(ExprKind::Bool(b), LTy::Bool, span);
                return self.held(e, &LTy::Bool, &answer(false), &mut |_| Ok(answer(true)));
            }
            K::Binary(op @ (BinOp::And | BinOp::Implies), l, r) if binds(l) => {
                let unmet = Expr::new(ExprKind::Bool(*op == BinOp::Implies), LTy::Bool, span);
                // It stands where the whole does: a law that is one has it for its text.
                let whole = self.held(l, &LTy::Bool, &unmet, &mut |code| code.expr(r))?;
                return Ok(Expr { span, ..whole });
            }
            K::If { cond, then, els } if binds(cond) => return self.choice(e, cond, then, els),
            K::Is { value, pattern, .. } => {
                let value = self.boxed(value)?;
                let mark = self.mark();
                let pat = self.pattern(pattern, &value.ty, span)?;
                self.reset(mark);
                ExprKind::Is { value, pat }
            }
            K::Unary(UnOp::Not, x) => {
                ExprKind::Prim { op: Prim::Not, args: vec![self.expr(x)?], fits: false, divides: false }
            }
            K::Unary(UnOp::Neg, x) => {
                let x = self.expr(x)?;
                return Ok(self.negated(x, span));
            }
            K::Unary(UnOp::Pos, x) => return self.expr(x),
            K::Unary(op, _) => return Err(self.unsupported(span, format!("`{op:?}` outside machine altitude"))),
            K::Binary(op, l, r) => return self.binary(e, *op, l, r),
            K::Compare(first, rest) => self.compare(first, rest)?,
            K::Range { lo, hi, inclusive } => {
                let ends = vec![self.expr(lo)?, self.expr(hi)?];
                let [lo, hi] = <[Expr; 2]>::try_from(self.comparable(ends)?)
                    .map_err(|_| self.unsupported(span, "a range without its two ends"))?;
                let ty = LTy::range(if lo.ty == LTy::Never { hi.ty.clone() } else { lo.ty.clone() });
                let kind = ExprKind::Range { lo: Box::new(lo), hi: Box::new(hi), inclusive: *inclusive };
                return Ok(Expr::new(kind, ty, span));
            }
            K::Around { x, by } => return self.around(x, by, span),
            K::Tuple(xs) => ExprKind::Tuple(self.exprs(xs)?),
            K::List(xs) => ExprKind::List(self.exprs(xs)?),
            K::SetOf(xs) => ExprKind::SetOf(self.exprs(xs)?),
            K::MapOf(pairs) => {
                let mut out = Vec::new();
                for (k, v) in pairs {
                    out.push((self.expr(k)?, self.expr(v)?));
                }
                ExprKind::MapOf(out)
            }
            K::Lambda(id) => self.lambda(e, *id)?,
            K::If { cond, then, els } => {
                ExprKind::If { cond: self.boxed(cond)?, then: self.boxed(then)?, els: self.boxed(els)? }
            }
            K::Else { value, fallback, .. } => return self.or_else(e, value, fallback),
            K::Fail(f) => {
                return self.as_written(|t| {
                    let kind = ExprKind::Fail { name: f.error.name.clone(), ty: f.error.ty, args: t.failure(f)? };
                    Ok(Expr::new(kind, t.ty(e)?, span))
                });
            }
            K::Match { scrutinee, arms } => {
                let scrutinee = self.boxed(scrutinee)?;
                let mut out = Vec::new();
                for a in arms {
                    let mark = self.mark();
                    let pat = self.pattern(&a.pattern, &scrutinee.ty, a.span)?;
                    let value = self.expr(&a.value)?;
                    self.reset(mark);
                    out.push(Arm { pat, value });
                }
                ExprKind::Match { scrutinee, arms: out }
            }
            K::TryCall(call) => ExprKind::TryCall(self.boxed(call)?),
            K::Premise(holds) if self.may_fail(holds) => {
                either(self.expr(holds)?, Expr::new(ExprKind::Bool(false), LTy::Bool, span), false)
            }
            K::Premise(holds) => return self.expr(holds),
            K::Block(b) => {
                let ty = self.ty(e)?;
                ExprKind::Block(self.value_block(b, ty)?)
            }
            K::EffectRead(x) if let Some(op) = self.engine(*x, span)? => ExprKind::Engine { op, args: Vec::new() },
            K::EffectRead(x) => ExprKind::EffectRead { handler: x.handler, op: x.op, name: prog.effect_name(*x) },
            K::Emit { event, args } => ExprKind::Emit { event: *event, args: self.args(args)? },
            K::Start { task, args } => ExprKind::Start { task: *task, args: self.args(args)? },
            // `expand` numbers the sites.
            K::All { branches } => ExprKind::All { site: 0, branches: self.branches(branches)? },
            K::Race { branches, timeout } => ExprKind::Race {
                site: 0,
                branches: self.branches(branches)?,
                timeout: timeout.as_ref().map(|t| self.boxed(t)).transpose()?,
            },
            K::Liveness { trace, here, within, pred } => {
                let mut named = |n: &ir::Name| -> R<Box<Expr>> {
                    Ok(Box::new(Expr::new(ExprKind::Local(n.to_string()), self.local(n, span)?, span)))
                };
                let (trace, here) = (named(trace)?, here.as_ref().map(named).transpose()?);
                let within = within.as_ref().map(|d| self.boxed(d)).transpose()?;
                ExprKind::Liveness { trace, here, within, pred: self.boxed(pred)? }
            }
            K::Hole { name, .. } => ExprKind::Hole(name.clone()),
            K::Generic(i) => match self.low.targs.get(*i as usize).cloned().and_then(|a| self.low.generic_arg(&a)) {
                Some(GenericArg::Size(n)) => ExprKind::Int(n),
                _ => return Err(self.unsupported(span, e.kind.form())),
            },
            K::ArrayFill(x) => {
                let ty = self.ty(e)?;
                let LTy::Array(_, n) = ty else { return Err(self.unsupported(span, e.kind.form())) };
                let n = Expr::new(ExprKind::Int(i128::from(n)), LTy::Int, span);
                return Ok(Expr::prim(Prim::ArrayFill, vec![self.expr(x)?, n], ty, span));
            }
            K::Quant(..) | K::Borrow { .. } | K::Atomic { .. } | K::Device { .. } | K::DeviceWrites(_) => {
                return Err(self.unsupported(span, e.kind.form()));
            }
        };
        Ok(Expr::new(kind, self.ty(e)?, span))
    }

    fn with(&mut self, recv: &'p ir::Expr, fields: &'p [(ir::Name, ir::Expr)], span: Span) -> R<ExprKind> {
        let recv = self.boxed(recv)?;
        let record = match recv.ty {
            LTy::Named(t) => Some((t, &self.low.prog.ty(self.low.declared(t).0).def)),
            _ => None,
        };
        let Some((ty, ir::TypeDef::Record(declared))) = record else {
            return Err(self.unsupported(span, "`.with` on a value that is not a record"));
        };
        let mut changes = Vec::new();
        for (name, x) in fields {
            let Some(i) = declared.iter().position(|f| f.name == *name) else {
                return Err(self.unsupported(span, format!("the field `{name}`")));
            };
            changes.push((id32(i), self.expr(x)?));
        }
        Ok(ExprKind::With { recv, ty, changes })
    }

    /// `value else fallback`. The LIR has two: one for a failure, one for a `none` too. `a else b` that gives an
    /// Option gives the first that is there, so its `a` is wrapped once more: only the outer Option is taken off.
    fn or_else(&mut self, e: &'p ir::Expr, value: &'p ir::Expr, fallback: &'p ir::Expr) -> R<Expr> {
        let ty = self.ty(e)?;
        match self.low.typed.else_kind(e) {
            // `a else b else c` with two Options is `a else (b else c)`: neither is wrapped.
            Some(ElseKind::Unwrap) => {
                if let K::Else { value: a, fallback: b, .. } = &value.kind
                    && self.low.typed.else_kind(value) == Some(ElseKind::FirstSome)
                {
                    let (a, b) = (self.expr(a)?, self.expr(b)?);
                    let c = self.expr(fallback)?;
                    let rest = Expr::new(either(b, c, true), ty.clone(), e.span);
                    return Ok(Expr::new(either(a, rest, true), ty, e.span));
                }
                let kind = either(self.expr(value)?, self.expr(fallback)?, true);
                Ok(Expr::new(kind, ty, e.span))
            }
            Some(ElseKind::FirstSome) => {
                let value = wrapped(self.low.prog.option_type, self.expr(value)?);
                Ok(Expr::new(either(value, self.expr(fallback)?, true), ty, e.span))
            }
            Some(ElseKind::Handle) | None => {
                Ok(Expr::new(either(self.expr(value)?, self.expr(fallback)?, false), ty, e.span))
            }
        }
    }

    fn lambda(&mut self, e: &'p ir::Expr, id: ir::LambdaId) -> R<ExprKind> {
        let lam = self.low.prog.lambda(id);
        let (params, result) = self.func(e)?;
        let mark = self.mark();
        self.open_lambda();
        for (n, t) in lam.params.iter().zip(&params) {
            self.bind(n, t.clone());
        }
        let body = match &lam.body {
            IrBody::Expr(x) => self.expr(x).map(LambdaBody::Expr),
            IrBody::Block(b) => self.value_block(b, result.clone()).map(LambdaBody::Block),
        };
        let captures = self.close_lambda();
        self.reset(mark);
        let params = lam.params.iter().map(ToString::to_string).zip(params).collect();
        Ok(ExprKind::Lambda(Box::new(Lambda { params, captures, result, body: body? })))
    }

    /// One for each parameter, `None` for one that takes its default.
    fn args(&mut self, args: &'p ir::Args) -> R<Vec<Option<Expr>>> {
        let written = args.written().iter().map(|i| *i as usize);
        let written: Vec<(usize, &ir::Expr)> = written.filter_map(|i| Some((i, args.get(i)?.as_ref()?))).collect();
        self.by_place(args.len(), &written)
    }

    fn branches(&mut self, all: &'p [ir::Branch]) -> R<Vec<Expr>> {
        all.iter().map(|b| self.expr(&b.value)).collect()
    }

    /// What the kernel performs of `x`: the handlers of core are not in the LIR.
    fn engine(&self, x: ir::Effect, span: Span) -> R<Option<EngineOp>> {
        let prog = self.low.prog;
        match prog.effect_op(x).and_then(|o| o.native) {
            None => Ok(None),
            Some(
                op @ (EngineOp::ClockNow
                | EngineOp::ClockAt
                | EngineOp::ClockAdvance
                | EngineOp::IdFresh
                | EngineOp::RandomInt
                | EngineOp::RandomToken
                | EngineOp::RandomSeed
                | EngineOp::StoreConflict
                | EngineOp::NetDrop
                | EngineOp::NetDuplicate
                | EngineOp::TasksDrain
                | EngineOp::TasksDead),
            ) => Ok(Some(op)),
            Some(_) => Err(self.unsupported(span, format!("`{}`", prog.effect_name(x)))),
        }
    }

    /// The declared type that `e` is of.
    fn named(&mut self, e: &ir::Expr) -> R<ir::TypeId> {
        match self.ty(e)? {
            LTy::Named(t) => Ok(t),
            _ => Err(self.unsupported(e.span, "a value of a type that is not declared")),
        }
    }

    fn call(&mut self, e: &'p ir::Expr, callee: Callee, args: &'p ir::Args) -> R<ExprKind> {
        let (prog, span) = (self.low.prog, e.span);
        let info = match callee {
            Callee::Fn(f) => Some(&prog.func(f).info),
            Callee::Rule(r) => Some(&prog.rule(r).info),
            _ => None,
        };
        if let Callee::Fn(f) = callee
            && let Some(op) = asks(prog, f)
        {
            return Ok(ExprKind::Engine { op, args: Vec::new() });
        }
        if callee == Callee::Rule(prog.core.ids.crash) {
            return Ok(ExprKind::Engine { op: EngineOp::Crash, args: Vec::new() });
        }
        if let Some(info) = info.filter(|info| prog.is_core(info)) {
            return Err(self.unsupported(span, format!("`{}`", info.name)));
        }
        Ok(match callee {
            Callee::Fn(f) => {
                let of = self.low.closed(self.low.typed.inst(e));
                ExprKind::CallFn { func: self.low.fn_instance(f, of), args: self.args(args)? }
            }
            Callee::Rule(rule) => {
                let own = self.low.closed(self.low.typed.inst(e));
                let result = prog.rule(rule).result.as_ref();
                let ty = self.low.with_args(own.clone(), |low| low.result(ir::DeclRef::Rule(rule), result))?;
                let call = ExprKind::CallRule { rule: self.low.rule_instance(rule, own), args: self.args(args)? };
                self.ask_call(rule, call, ty, span)?
            }
            Callee::Record(_) => ExprKind::Construct { ty: self.named(e)?, tag: None, args: self.args(args)? },
            Callee::Variant(ty, tag) if ty == prog.option_type => match &**args {
                [Some(x)] if tag == ir::SOME_TAG => ExprKind::Some(self.boxed(x)?),
                _ => return Err(self.unsupported(span, "an Option built other than `Some(x)` or `none`")),
            },
            Callee::Variant(ty, _) if ty == prog.result_type => {
                return Err(self.unsupported(span, "building `Ok(..)` or `Err(..)` outside a pattern"));
            }
            Callee::Variant(_, tag) => {
                ExprKind::Construct { ty: self.named(e)?, tag: Some(tag), args: self.args(args)? }
            }
            Callee::Effect(x) => {
                let engine = self.engine(x, span)?;
                let ps = prog.effect_op(x).and_then(|o| o.params.as_deref()).unwrap_or(&[]);
                let mut given = Vec::new();
                for (a, p) in args.iter().zip(ps) {
                    let Some(a) = a.as_ref().or(p.default.as_ref().filter(|d| !names_one_of(prog, d, ps))) else {
                        let what = format!("a default of `{}` that needs another argument", p.name);
                        return Err(self.unsupported(span, what));
                    };
                    given.push(self.expr(a)?);
                }
                match engine {
                    Some(op) => ExprKind::Engine { op, args: given },
                    None => ExprKind::Effect { handler: x.handler, op: x.op, name: prog.effect_name(x), args: given },
                }
            }
            Callee::Word(w) => self.of_word(w, false, args, span)?,
            Callee::OnType(w, ir::OnType::Wrap) => self.of_word(w, true, args, span)?,
            Callee::OnType(w, ir::OnType::OfBytes) => self.of_bytes(w, args, span)?.kind,
            Callee::Token => match &args[..] {
                [Some(text)] => ExprKind::Cast(self.boxed(text)?),
                _ => return Err(self.unsupported(span, callee.form())),
            },
            Callee::Id => {
                let [Some(n)] = &**args else { return Err(self.unsupported(span, "an id of no number")) };
                match self.expr(n)? {
                    // As it is written anywhere else: a literal of the type.
                    Expr { kind: ExprKind::Int(n), .. } => ExprKind::Int(n),
                    n => ExprKind::Cast(Box::new(n)),
                }
            }
        })
    }

    fn binary(&mut self, e: &'p ir::Expr, op: BinOp, l: &'p ir::Expr, r: &'p ir::Expr) -> R<Expr> {
        let ty = self.ty(e)?;
        let (l, r) = (self.expr(l)?, self.expr(r)?);
        let logic = match op {
            BinOp::And => Logic::And,
            BinOp::Or => Logic::Or,
            BinOp::Implies => Logic::Implies,
            _ => return self.arithmetic(op, l, r, ty, e.span),
        };
        Ok(Expr::new(ExprKind::Logic { op: logic, left: Box::new(l), right: Box::new(r) }, ty, e.span))
    }

    fn compare(&mut self, first: &'p ir::Expr, rest: &'p [(CmpOp, ir::Expr)]) -> R<ExprKind> {
        let mut operands = vec![self.expr(first)?];
        for (_, x) in rest {
            operands.push(self.expr(x)?);
        }
        let mut operands = self.comparable(operands)?.into_iter();
        let head = operands.next().ok_or_else(|| self.unsupported(first.span, "a comparison of nothing"))?;
        let mut left = head.ty.clone();
        let mut links = Vec::new();
        for ((op, _), right) in rest.iter().zip(operands) {
            let right = if *op == CmpOp::In && matches!(right.ty, LTy::Array(..)) { items(right) } else { right };
            let prim = match op {
                CmpOp::Eq => Prim::Eq,
                CmpOp::Ne => Prim::Ne,
                CmpOp::In => match &right.ty {
                    LTy::List(_) => Prim::ListContains,
                    LTy::Set(_) => Prim::SetContains,
                    LTy::Map(..) => Prim::MapHas,
                    LTy::Range(of) if **of == LTy::Int => Prim::RangeHas,
                    LTy::Range(_) => Prim::RangeHasOf,
                    LTy::Text => Prim::TextContains,
                    _ => return Err(self.unsupported(right.span, "`in` of this value")),
                },
                CmpOp::Lt | CmpOp::Le | CmpOp::Gt | CmpOp::Ge => self.ordered(*op, &left, &right.ty, right.span)?,
            };
            left = right.ty.clone();
            links.push((prim, right));
        }
        Ok(ExprKind::Compare { first: Box::new(head), links })
    }
}

/// What a `fn` of core asks the kernel that does nothing else: `now()` is `clock.now`.
fn asks(prog: &ir::Program, f: ir::FnId) -> Option<EngineOp> {
    let d = prog.func(f);
    let ir::Body::Define(ir::Expr { kind: K::EffectRead(x), .. }) = &d.body else { return None };
    prog.effect_op(*x).and_then(|o| o.native).filter(|_| prog.is_core(&d.info) && d.params.is_empty())
}

fn either(value: Expr, fallback: Expr, unwrap: bool) -> ExprKind {
    ExprKind::Else { value: Box::new(value), fallback: Box::new(fallback), unwrap }
}

/// `Some(x)` as `Some(Some(x))`, `none` as itself.
fn wrapped(option: ir::TypeId, e: Expr) -> Expr {
    let (span, inside) = (e.span, e.ty.clone());
    let ty = LTy::option(inside.clone());
    let there = Pat {
        steps: vec![
            PatStep::Tag { path: Vec::new(), ty: option, tag: ir::SOME_TAG },
            PatStep::Bind { name: "$value".into(), path: Vec::new(), ty: inside.clone() },
        ],
    };
    let local = Expr::new(ExprKind::Local("$value".into()), inside, span);
    let some = Expr::new(ExprKind::Some(Box::new(local)), ty.clone(), span);
    let none = Expr::new(ExprKind::None, ty.clone(), span);
    let arms = vec![Arm { pat: there, value: some }, Arm { pat: Pat::default(), value: none }];
    Expr::new(ExprKind::Match { scrutinee: Box::new(e), arms }, ty, span)
}

/// The divisor of the division that `e` was lowered to is no 0. It may stand in what rounds it, or cuts it to a word.
fn mark_division(e: &mut Expr) {
    match &mut e.kind {
        ExprKind::Prim { op: Prim::IntMod | Prim::IntDivRound | Prim::IntSplit | Prim::ExactDiv, divides, .. } => {
            *divides = true;
        }
        ExprKind::Prim { op: Prim::ExactRound | Prim::IntWrap, args, .. } => {
            args.first_mut().into_iter().for_each(mark_division);
        }
        _ => {}
    }
}

/// Whether every value of its representation is one of `t`.
fn plain(t: &ir::Ty) -> bool {
    use ir::Ty::*;
    matches!(t, Unit | Bool | Int | Text | Time | Date | Float | Word(_) | Decimal(_) | Qty(..))
        || matches!(t, Option(_) | List(_) | Set(_) | Map(..) | Tuple(_)) && t.inside().into_iter().all(plain)
}

/// Whether `e`, the default of one of `params`, reads another: where it is left out, it means nothing by itself.
fn names_one_of(prog: &ir::Program, e: &ir::Expr, params: &[ir::Param]) -> bool {
    let mut names = false;
    ir::visit::walk_expr(prog, e, &mut |x| {
        names |= matches!(&x.kind, K::Local(n) if params.iter().any(|p| p.name == *n));
    });
    names
}
