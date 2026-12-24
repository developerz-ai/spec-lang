//! Expression evaluation.

mod altitude;
mod call;
mod contract;
pub(crate) mod entries;
mod env;
mod glance;
mod items;
mod judge;
mod number;
pub(crate) mod ops;
mod pattern;
mod place;
mod stmt;

use crate::display::{interpolate, show};
use crate::error::{Halt, Halted};
use crate::interp::Interp;
use crate::machine::Frame;
use crate::value::{Closure, Failure, RangeValue, Value};
use spec_lang_diag::Diag;
use spec_lang_ir::num::Num;
use spec_lang_ir::{Arg, Expr, ExprKind, InterpPart, LambdaBody, NONE_TAG, SOME_TAG};
use spec_lang_types::{ElseKind, Member, Type};
use spec_lang_world::room;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

pub use env::Env;
pub(crate) use env::Room;
pub(crate) use items::MOST;
pub(crate) use number::{decimal, exact, with_unit};
pub use place::Key;
pub(crate) use place::{mutated, part, part_mut, put, within_type};
pub use stmt::Flow;

pub(crate) fn runtime(span: spec_lang_syntax::Span, msg: impl Into<String>) -> Halt {
    Diag::error("E-RUNTIME", span, msg).into()
}

/// Arguments, those with a name by it.
type Given<'e> = Vec<(Option<&'e str>, Value)>;

impl Interp<'_> {
    pub(crate) fn eval(&mut self, env: &mut Env, e: &Expr) -> Halted<Value> {
        if let Some(v) = self.glance(env, e) {
            return Ok(v.into_owned());
        }
        self.tick(e.span)?;
        let v = self.nest(Some(e.span), |it| it.eval_kind(env, e))?;
        // What is made of whole texts and collections is paid by its size, or one that doubles in a loop would never end.
        if let ExprKind::Interp(_) | ExprKind::Binary(..) | ExprKind::Method { .. } = &e.kind {
            self.pay(&v, e.span)?;
        }
        Ok(v)
    }

    fn eval_kind(&mut self, env: &mut Env, e: &Expr) -> Halted<Value> {
        match &e.kind {
            ExprKind::Unit => Ok(Value::Unit),
            ExprKind::Bool(b) => Ok(Value::Bool(*b)),
            ExprKind::Int(n) => match self.typed.ty(e) {
                None | Some(Type::Int(_)) => Ok(Value::Int(*n)),
                Some(_) => self.number(e, &Num::from(*n)),
            },
            ExprKind::Num(n) => self.number(e, n),
            ExprKind::Text(t) => Ok(Value::text(t)),
            ExprKind::Lit(l) => Ok(number::literal(l)),
            ExprKind::Interp(parts) => {
                let mut s = String::new();
                for p in parts {
                    match p {
                        InterpPart::Lit(l) => s.push_str(l),
                        InterpPart::Expr(x) => {
                            let v = self.eval(env, x)?;
                            s.push_str(&interpolate(self.prog, &v));
                            room::cost(s.len(), true).map_err(|why| runtime(x.span, why))?;
                        }
                    }
                }
                Ok(Value::text(&s))
            }
            ExprKind::Local(n) => {
                env.get(*n).cloned().ok_or_else(|| runtime(e.span, format!("`{n}` has no value here")))
            }
            ExprKind::Const(c) => self.constant(*c),
            ExprKind::State(s) if matches!(self.machine.frame, Frame::Task(_)) => self.look(*s, e.span),
            ExprKind::State(s) => self.state(*s, e.span),
            ExprKind::Variant { ty, tag } => Ok(Value::Variant(*ty, *tag, self.nothing.clone())),
            ExprKind::Generic(i) => env
                .size(*i)
                .map(Value::Int)
                .ok_or_else(|| runtime(e.span, "this parameter of the type has no value here")),
            ExprKind::Call { callee, targs, args } => self.eval_call(env, e, *callee, targs, args),
            ExprKind::TryCall(x) => self.try_call(env, x),
            ExprKind::Premise(x) => match self.eval(env, x) {
                Err(Halt::Fail(_)) => {
                    self.missed = None;
                    Ok(Value::Bool(false))
                }
                holds => holds,
            },
            ExprKind::CallValue { callee, args } => {
                let f = self.eval(env, callee)?;
                let mut vals = Vec::with_capacity(args.len());
                for a in args {
                    vals.push(self.eval(env, a)?);
                }
                self.apply(&f, vals, e.span)
            }
            ExprKind::Method { recv, name, args } => {
                let r = self.eval(env, recv).map(|v| self.stands_for(recv, v))?;
                if let Some(answer) = self.each(env, &r, name, args, e) {
                    return answer;
                }
                let vals = self.eval_given(env, args)?;
                self.method(r, name, vals, e)
            }
            ExprKind::Prop { recv, name } => {
                let r = self.eval(env, recv)?;
                if let (Value::World(w), Some(Member::WorldState(s))) = (&r, self.typed.member(e)) {
                    return self.state_of(w, *s, e.span);
                }
                self.prop(self.stands_for(recv, r), *name, e.span)
            }
            ExprKind::Index { recv, key } => {
                let r = self.eval(env, recv).map(|v| self.stands_for(recv, v))?;
                let k = self.eval(env, key)?;
                self.index(&r, &k, e.span)
            }
            ExprKind::With { recv, fields } => {
                let r = self.eval(env, recv)?;
                let mut vals = Vec::new();
                for (n, x) in fields {
                    vals.push((*n, self.eval(env, x)?));
                }
                self.with(env, e, r, vals)
            }
            ExprKind::Is { value, pattern, .. } => {
                let v = self.eval(env, value)?;
                self.is(env, &v, pattern)
            }
            ExprKind::Unary(op, x) => {
                let v = self.eval(env, x)?;
                self.unary(*op, v, e.span)
            }
            ExprKind::Binary(op, l, r) => self.binary(env, *op, l, r, e.span),
            ExprKind::Compare(first, rest) => self.compare(env, first, rest, |_, _, _, _| ()),
            ExprKind::Range { lo, hi, inclusive } => {
                let lo = self.eval(env, lo)?;
                let hi = self.eval(env, hi)?;
                match (&lo, &hi) {
                    (Value::Int(_), Value::Int(_)) => {
                        Ok(Value::Range(Rc::new(RangeValue { lo, hi, inclusive: *inclusive })))
                    }
                    (a, b) if a.is_measure() && b.is_measure() => self.range(lo, hi, *inclusive, e.span),
                    (a, b) => Err(runtime(
                        e.span,
                        format!("a range needs Int bounds, found {} and {}", show(self.prog, a), show(self.prog, b)),
                    )),
                }
            }
            ExprKind::Around { x, by } => self.around(env, x, by, e.span),
            ExprKind::Tuple(xs) => Ok(Value::Tuple(self.parts(env, xs)?)),
            ExprKind::List(xs) => {
                let items = self.eval_all(env, xs)?;
                let is_array = matches!(self.typed.ty(e), Some(Type::Array(..)));
                Ok(if is_array { Value::Array(Rc::new(items)) } else { Value::list(items) })
            }
            ExprKind::SetOf(xs) => {
                let vals = self.eval_all(env, xs)?;
                for v in &vals {
                    self.need_comparable(v, e.span)?;
                }
                Ok(Value::Set(Rc::new(vals.into_iter().collect::<BTreeSet<_>>())))
            }
            ExprKind::MapOf(pairs) => {
                let mut m = BTreeMap::new();
                for (k, v) in pairs {
                    let k = self.eval(env, k)?;
                    self.need_comparable(&k, e.span)?;
                    let v = self.eval(env, v)?;
                    m.insert(k, v);
                }
                Ok(Value::Map(Rc::new(m)))
            }
            ExprKind::ArrayFill(x) => self.array_fill(env, e, x),
            ExprKind::Lambda(id) => {
                let (captured, targs, olds) = (env.all(), env.targs.clone(), env.olds.clone());
                Ok(Value::Func(Rc::new(Closure { lambda: *id, captured, targs, olds })))
            }
            ExprKind::If { cond, then, els } => {
                let mark = env.mark();
                let holds = self.eval(env, cond)?;
                self.went(cond.span, &holds);
                self.decides("if", cond.span, &holds);
                let v = match holds {
                    Value::Bool(true) => self.eval(env, then),
                    Value::Bool(false) => self.eval(env, els),
                    v => Err(self.not_bool(&v, cond.span)),
                };
                env.truncate(mark);
                v
            }
            ExprKind::Else { value, fallback } => match self.eval(env, value) {
                Ok(Value::Variant(t, tag, fields)) if t == self.prog.option_type => {
                    match (self.typed.else_kind(e), tag) {
                        (Some(ElseKind::Unwrap), SOME_TAG) => Ok(fields.first().cloned().unwrap_or(Value::Unit)),
                        (Some(ElseKind::Unwrap | ElseKind::FirstSome), NONE_TAG) => self.eval(env, fallback),
                        _ => Ok(Value::Variant(t, tag, fields)),
                    }
                }
                Ok(v) => Ok(v),
                Err(Halt::Fail(_)) => {
                    self.missed = None;
                    self.eval(env, fallback)
                }
                Err(h) => Err(h),
            },
            ExprKind::Fail(f) => Err(Halt::Fail(self.failure(env, f)?)),
            ExprKind::Match { scrutinee, arms } => {
                let v = self.eval(env, scrutinee)?;
                for arm in arms {
                    let mark = env.mark();
                    if self.matches(env, &v, &arm.pattern)? {
                        self.went(arm.span, &Value::Bool(true));
                        self.takes(arm.span);
                        let r = self.eval(env, &arm.value);
                        env.truncate(mark);
                        return r;
                    }
                    env.truncate(mark);
                }
                Err(runtime(e.span, format!("no arm matches {}", self.told(scrutinee.span, &v))))
            }
            ExprKind::Block(b) => match self.exec_block(env, b)? {
                Flow::Return(v) => Ok(v),
                Flow::Normal => Ok(Value::Unit),
            },
            ExprKind::EffectRead(x) => self.run_effect(*x, Vec::new(), e.span),
            ExprKind::Hole { name, .. } => self.at_hole(env, name, e.span),
            ExprKind::Old(x) => self.old(env, x),
            ExprKind::Emit { event, args } => self.emit(env, *event, args, e.span),
            ExprKind::Start { task, args } => self.start(env, *task, args, e.span),
            ExprKind::All { branches } => self.all(env, branches, e.span),
            ExprKind::Race { branches, timeout } => self.race(env, branches, timeout.as_deref(), e.span),
            ExprKind::Liveness { trace, here, within, pred } => {
                self.liveness(env, *trace, *here, within.as_deref(), pred, e.span)
            }
            ExprKind::Borrow { place, .. } => self.borrow(env, place),
            ExprKind::Take { name, how } => self.take(env, *name, *how, e.span),
            ExprKind::Mint { ty, value } => self.mint(env, *ty, value),
            ExprKind::Atomic { place, op, args, order: _ } => self.atomic(env, place, *op, args, e.span),
            ExprKind::Device { device, field, op: _, value } => {
                self.device(env, (*device, *field), value.as_deref(), e.span)
            }
            ExprKind::DeviceWrites(d) => self.device_writes(*d),
            ExprKind::LiveValues { world, ty } => self.live_values(env, world, *ty, e.span),
        }
    }

    /// The failure `f` makes: its error, and the data it holds.
    pub fn failure(&mut self, env: &mut Env, f: &spec_lang_ir::Failure) -> Halted<Rc<Failure>> {
        let data = self.eval_args(env, &f.args)?;
        let data = match f.error.ty.map(|t| &self.prog.ty(t).def) {
            // A step or a row may expect it by its name alone.
            Some(spec_lang_ir::TypeDef::Record(fields)) if !f.args.is_empty() => {
                self.fields_of(fields, &[], data, f.error.span)?
            }
            _ => data.into_iter().flatten().collect(),
        };
        Ok(Rc::new(Failure { name: f.error.name.clone(), ty: f.error.ty, data }))
    }

    /// What a method is called on, and its arguments.
    fn receiver<'e>(&mut self, env: &mut Env, recv: &Expr, args: &'e [Arg]) -> Halted<(Value, Given<'e>)> {
        let r = self.eval(env, recv).map(|v| self.stands_for(recv, v))?;
        Ok((r, self.eval_given(env, args)?))
    }

    fn eval_given<'e>(&mut self, env: &mut Env, args: &'e [Arg]) -> Halted<Given<'e>> {
        let mut vals = Vec::with_capacity(args.len());
        for a in args {
            vals.push((a.name.as_deref(), self.eval(env, &a.value)?));
        }
        Ok(vals)
    }

    /// The values of `xs`, together in one place of memory.
    fn parts<'e>(&mut self, env: &mut Env, xs: impl IntoIterator<Item = &'e Expr>) -> Halted<Rc<[Value]>> {
        let from = self.operands.len();
        for x in xs {
            match self.eval(env, x) {
                Ok(v) => self.operands.push(v),
                Err(halt) => {
                    self.operands.truncate(from);
                    return Err(halt);
                }
            }
        }
        Ok(self.operands.drain(from..).collect())
    }

    pub(crate) fn eval_all(&mut self, env: &mut Env, xs: &[Expr]) -> Halted<Vec<Value>> {
        let mut out = Vec::with_capacity(xs.len());
        for x in xs {
            out.push(self.eval(env, x)?);
        }
        Ok(out)
    }

    pub(crate) fn need_comparable(&self, v: &Value, span: spec_lang_syntax::Span) -> Halted<()> {
        if v.comparable() {
            Ok(())
        } else {
            Err(runtime(span, "a function is not a value that can be compared or kept in a Set or Map key"))
        }
    }

    pub(crate) fn not_bool(&self, v: &Value, span: spec_lang_syntax::Span) -> Halt {
        Diag::error("E-TYPE-MISMATCH", span, "a condition is a Bool").with_expected("Bool", show(self.prog, v)).into()
    }

    /// Call a function value with positional arguments.
    pub(crate) fn apply(
        &mut self,
        f: &Value,
        args: impl IntoIterator<Item = Value, IntoIter: ExactSizeIterator>,
        span: spec_lang_syntax::Span,
    ) -> Halted<Value> {
        let args = args.into_iter();
        let Value::Func(c) = f else {
            return Err(runtime(span, format!("{} is not a function", show(self.prog, f))));
        };
        let lambda = self.prog.lambda(c.lambda);
        if lambda.params.len() != args.len() {
            return Err(runtime(
                span,
                format!("the function takes {} argument(s), given {}", lambda.params.len(), args.len()),
            ));
        }
        let mut env = Env::of_lambda(&c.targs, &c.captured, lambda.params.len());
        env.olds.clone_from(&c.olds);
        for (p, a) in lambda.params.iter().zip(args) {
            env.push(*p, a);
        }
        match &lambda.body {
            LambdaBody::Expr(x) => self.eval(&mut env, x),
            LambdaBody::Block(b) => match self.exec_block(&mut env, b)? {
                Flow::Return(v) => Ok(v),
                Flow::Normal => Ok(Value::Unit),
            },
        }
    }
}
