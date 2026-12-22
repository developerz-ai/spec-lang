//! Expressions.

use super::cond::binds;
use super::instance::is_claimed;
use super::{Code, R, id32};
use crate::node::*;
use crate::prim::Prim;
use crate::ty::LTy;
use spec_lang_ir as ir;
use spec_lang_ir::{BinOp, Callee, CmpOp, ExprKind as K, InterpPart, LambdaBody as IrBody, UnOp};
use spec_lang_syntax::Span;
use spec_lang_types::ElseKind;

impl<'p> Code<'_, 'p> {
    pub(crate) fn exprs(&mut self, xs: &'p [ir::Expr]) -> R<Vec<Expr>> {
        xs.iter().map(|x| self.expr(x)).collect()
    }

    pub(super) fn boxed(&mut self, x: &'p ir::Expr) -> R<Box<Expr>> {
        self.expr(x).map(Box::new)
    }

    /// The data of a failure, every field given. What the type of an error claims of its data is not checked here.
    pub(crate) fn failure(&mut self, f: &'p ir::Failure) -> R<Vec<Expr>> {
        if let Some(ir::TypeDef::Record(fields)) = f.error.ty.map(|t| &self.low.prog.ty(t).def)
            && fields.iter().any(|f| !plain(&f.ty))
        {
            return Err(self.unsupported(f.error.span, "an error whose data has a claim"));
        }
        let data = f.args.iter().map(|a| match a {
            Some(x) => self.expr(x),
            None => Err(self.unsupported(f.error.span, "an error's field that takes its default")),
        });
        data.collect()
    }

    pub(crate) fn expr(&mut self, e: &'p ir::Expr) -> R<Expr> {
        let span = e.span;
        let prog = self.low.prog;
        let kind = match &e.kind {
            K::Unit => ExprKind::Unit,
            K::Bool(b) => ExprKind::Bool(*b),
            K::Int(n) => ExprKind::Int(*n),
            K::Text(t) => ExprKind::Text(t.clone()),
            K::Interp(parts) => {
                let mut out = Vec::new();
                for p in parts {
                    out.push(match p {
                        InterpPart::Lit(s) => Part::Lit(s.clone()),
                        InterpPart::Expr(x) => Part::Show(self.expr(x)?),
                    });
                }
                ExprKind::Interp(out)
            }
            K::Local(n) => {
                self.local(n, span)?;
                ExprKind::Local(n.clone())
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
            K::Call { callee, args, .. } => self.call(e, *callee, args)?,
            K::CallValue { callee, args } => {
                ExprKind::CallLambda { callee: self.boxed(callee)?, args: self.exprs(args)? }
            }
            K::Method { recv, name, args } => return self.method(e, recv, name, args),
            K::Prop { recv, name } => return self.prop(e, recv, name),
            K::Index { recv, key } => {
                let of = self.receiver(recv)?;
                let op = if matches!(of.ty, LTy::List(_)) { Prim::ListIndex } else { Prim::MapIndex };
                ExprKind::Prim { op, args: vec![of, self.expr(key)?], fits: false }
            }
            K::With { recv, fields } => self.with(recv, fields, span)?,
            // Nothing reads its names, unless its own pattern does.
            K::Is { .. } if binds(e) => {
                let answer = |b| Expr::new(ExprKind::Bool(b), LTy::Bool, span);
                return self.held(e, &LTy::Bool, &answer(false), &mut |_| Ok(answer(true)));
            }
            K::Binary(op @ (BinOp::And | BinOp::Implies), l, r) if binds(l) => {
                let unmet = Expr::new(ExprKind::Bool(*op == BinOp::Implies), LTy::Bool, span);
                return self.held(l, &LTy::Bool, &unmet, &mut |code| code.expr(r));
            }
            K::If { cond, then, els } if binds(cond) => return self.choice(e, cond, then, els),
            K::Is { value, pattern, .. } => {
                let value = self.boxed(value)?;
                let mark = self.mark();
                let pat = self.pattern(pattern, &value.ty, span)?;
                self.reset(mark);
                ExprKind::Is { value, pat }
            }
            K::Unary(UnOp::Not, x) => ExprKind::Prim { op: Prim::Not, args: vec![self.expr(x)?], fits: false },
            K::Unary(UnOp::Neg, x) => ExprKind::Prim { op: Prim::IntNeg, args: vec![self.expr(x)?], fits: false },
            K::Unary(UnOp::Pos, x) => return self.expr(x),
            K::Unary(op, _) => return Err(self.unsupported(span, format!("`{op:?}` outside machine altitude"))),
            K::Binary(op, l, r) => self.binary(*op, l, r, span)?,
            K::Compare(first, rest) => self.compare(first, rest)?,
            K::Range { lo, hi, inclusive } => {
                ExprKind::Range { lo: self.boxed(lo)?, hi: self.boxed(hi)?, inclusive: *inclusive }
            }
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
            K::Fail(f) => ExprKind::Fail { name: f.error.name.clone(), ty: f.error.ty, args: self.failure(f)? },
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
            K::Block(b) => {
                let ty = self.ty(e)?;
                ExprKind::Block(self.value_block(b, ty)?)
            }
            K::EffectRead(x) => {
                self.in_the_lir(*x, span)?;
                ExprKind::EffectRead { handler: x.handler, op: x.op, name: prog.effect_name(*x) }
            }
            K::Hole { name, .. } => ExprKind::Hole(name.clone()),
            K::Num(_)
            | K::Quant(..)
            | K::Lit(_)
            | K::Generic(_)
            | K::Around { .. }
            | K::ArrayFill(_)
            | K::Old(_)
            | K::Emit { .. }
            | K::Start { .. }
            | K::All { .. }
            | K::Race { .. }
            | K::Liveness { .. }
            | K::Borrow { .. }
            | K::Take { .. }
            | K::Mint { .. }
            | K::Atomic { .. }
            | K::Device { .. }
            | K::DeviceWrites(_)
            | K::LiveValues { .. } => return Err(self.unsupported(span, e.kind.form())),
        };
        Ok(Expr::new(kind, self.ty(e)?, span))
    }

    fn with(&mut self, recv: &'p ir::Expr, fields: &'p [(String, ir::Expr)], span: Span) -> R<ExprKind> {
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
        let params = lam.params.iter().cloned().zip(params).collect();
        Ok(ExprKind::Lambda(Box::new(Lambda { params, captures, result, body: body? })))
    }

    /// One for each parameter, `None` for one that takes its default.
    fn args(&mut self, args: &'p [Option<ir::Expr>]) -> R<Vec<Option<Expr>>> {
        args.iter().map(|a| a.as_ref().map(|x| self.expr(x)).transpose()).collect()
    }

    /// What core declares is not in the LIR.
    fn in_the_lir(&self, x: ir::Effect, span: Span) -> R<()> {
        let prog = self.low.prog;
        if prog.is_core(&prog.handler(x.handler).info) {
            return Err(self.unsupported(span, format!("`{}`", prog.effect_name(x))));
        }
        Ok(())
    }

    /// The declared type that `e` is of.
    fn named(&mut self, e: &ir::Expr) -> R<ir::TypeId> {
        match self.ty(e)? {
            LTy::Named(t) => Ok(t),
            _ => Err(self.unsupported(e.span, "a value of a type that is not declared")),
        }
    }

    fn call(&mut self, e: &'p ir::Expr, callee: Callee, args: &'p [Option<ir::Expr>]) -> R<ExprKind> {
        let (prog, span) = (self.low.prog, e.span);
        let info = match callee {
            Callee::Fn(f) => Some(&prog.func(f).info),
            Callee::Rule(r) => Some(&prog.rule(r).info),
            _ => None,
        };
        if let Some(info) = info.filter(|info| prog.is_core(info)) {
            return Err(self.unsupported(span, format!("`{}`", info.name)));
        }
        Ok(match callee {
            Callee::Fn(f) => {
                let of = self.low.closed(self.low.typed.inst(e));
                ExprKind::CallFn { func: self.low.fn_instance(f, of), args: self.args(args)? }
            }
            Callee::Rule(rule) => ExprKind::CallRule { rule, args: self.args(args)? },
            Callee::Record(_) => ExprKind::Construct { ty: self.named(e)?, tag: None, args: self.args(args)? },
            Callee::Variant(ty, tag) if ty == prog.option_type => match args {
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
                self.in_the_lir(x, span)?;
                let ps = prog.effect_op(x).and_then(|o| o.params.as_deref()).unwrap_or(&[]);
                let mut given = Vec::new();
                for (a, p) in args.iter().zip(ps) {
                    let Some(a) = a.as_ref().or(p.default.as_ref().filter(|d| !names_one_of(prog, d, ps))) else {
                        let what = format!("a default of `{}` that needs another argument", p.name);
                        return Err(self.unsupported(span, what));
                    };
                    given.push(self.expr(a)?);
                }
                ExprKind::Effect { handler: x.handler, op: x.op, name: prog.effect_name(x), args: given }
            }
            Callee::Id | Callee::Token | Callee::Word(_) | Callee::OnType(..) => {
                return Err(self.unsupported(span, callee.form()));
            }
        })
    }

    fn binary(&mut self, op: BinOp, l: &'p ir::Expr, r: &'p ir::Expr, span: Span) -> R<ExprKind> {
        let logic = match op {
            BinOp::And => Some(Logic::And),
            BinOp::Or => Some(Logic::Or),
            BinOp::Implies => Some(Logic::Implies),
            _ => None,
        };
        if let Some(op) = logic {
            return Ok(ExprKind::Logic { op, left: self.boxed(l)?, right: self.boxed(r)? });
        }
        let ty = self.either_type(l, r)?;
        let op = match (op, &ty) {
            // An operand that never gives a value leaves nothing to compute.
            (BinOp::Add, LTy::Int | LTy::Never) => Prim::IntAdd,
            (BinOp::Sub, LTy::Int | LTy::Never) => Prim::IntSub,
            (BinOp::Mul, LTy::Int | LTy::Never) => Prim::IntMul,
            (BinOp::Mod, LTy::Int | LTy::Never) => Prim::IntMod,
            (BinOp::Pow, LTy::Int | LTy::Never) => Prim::IntPow,
            (BinOp::Band, LTy::Int | LTy::Never) => Prim::IntBand,
            (BinOp::Bor, LTy::Int | LTy::Never) => Prim::IntBor,
            (BinOp::Bxor, LTy::Int | LTy::Never) => Prim::IntBxor,
            (BinOp::Shl, LTy::Int | LTy::Never) => Prim::IntShl,
            (BinOp::Shr, LTy::Int | LTy::Never) => Prim::IntShr,
            (BinOp::Add, LTy::List(_)) => Prim::ListConcat,
            (BinOp::Add, LTy::Set(_)) => Prim::SetUnion,
            (BinOp::Sub, LTy::Set(_)) => Prim::SetDifference,
            (op, _) => return Err(self.unsupported(span, format!("`{op:?}` on these values"))),
        };
        Ok(ExprKind::Prim { op, args: vec![self.expr(l)?, self.expr(r)?], fits: false })
    }

    fn compare(&mut self, first: &'p ir::Expr, rest: &'p [(CmpOp, ir::Expr)]) -> R<ExprKind> {
        let mut links = Vec::new();
        let head = self.boxed(first)?;
        let mut left = first;
        for (op, right) in rest {
            let prim = match op {
                CmpOp::Eq => Prim::Eq,
                CmpOp::Ne => Prim::Ne,
                CmpOp::In => match self.ty(right)? {
                    LTy::List(_) => Prim::ListContains,
                    LTy::Set(_) => Prim::SetContains,
                    LTy::Map(..) => Prim::MapHas,
                    LTy::Range(_) => Prim::RangeHas,
                    LTy::Text => Prim::TextContains,
                    _ => return Err(self.unsupported(right.span, "`in` of this value")),
                },
                CmpOp::Lt | CmpOp::Le | CmpOp::Gt | CmpOp::Ge => {
                    let text = match self.either_type(left, right)? {
                        LTy::Int | LTy::Never => false,
                        LTy::Text => true,
                        _ => return Err(self.unsupported(right.span, "an order of these values")),
                    };
                    match (op, text) {
                        (CmpOp::Lt, false) => Prim::IntLt,
                        (CmpOp::Le, false) => Prim::IntLe,
                        (CmpOp::Gt, false) => Prim::IntGt,
                        (_, false) => Prim::IntGe,
                        (CmpOp::Lt, true) => Prim::TextLt,
                        (CmpOp::Le, true) => Prim::TextLe,
                        (CmpOp::Gt, true) => Prim::TextGt,
                        (_, true) => Prim::TextGe,
                    }
                }
            };
            links.push((prim, self.expr(right)?));
            left = right;
        }
        Ok(ExprKind::Compare { first: head, links })
    }

    /// The type two operands share: one of them may never give a value.
    fn either_type(&mut self, l: &ir::Expr, r: &ir::Expr) -> R<LTy> {
        match self.ty(l)? {
            LTy::Never => self.ty(r),
            t => Ok(t),
        }
    }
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

/// Whether every value of its representation is one of `t`.
fn plain(t: &ir::Ty) -> bool {
    matches!(t, ir::Ty::Unit | ir::Ty::Bool | ir::Ty::Int | ir::Ty::Text)
        || matches!(t, ir::Ty::Option(_) | ir::Ty::List(_) | ir::Ty::Set(_) | ir::Ty::Map(..) | ir::Ty::Tuple(_))
            && t.inside().into_iter().all(plain)
}

/// Whether `e`, the default of one of `params`, reads another: where it is left out, it means nothing by itself.
fn names_one_of(prog: &ir::Program, e: &ir::Expr, params: &[ir::Param]) -> bool {
    let mut names = false;
    ir::visit::walk_expr(prog, e, &mut |x| {
        names |= matches!(&x.kind, K::Local(n) if params.iter().any(|p| p.name == *n));
    });
    names
}
