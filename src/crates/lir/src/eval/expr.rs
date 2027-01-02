//! Expressions.

use super::machine::{Env, Flow, Halt, Halted, Machine, mismatch, runtime, too_large};
use super::show::{interpolate, said};
use super::value::{Bounds, Closure, Failure, Value};
use crate::node::*;
use crate::prim::Prim;
use crate::program::TypeDef;
use crate::ty::LTy;
use spec_lang_diag::Diag;
use spec_lang_syntax::Span;
use spec_lang_world::room;
use spec_lang_world::table::Table;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

impl<'l> Machine<'l> {
    pub(crate) fn eval_all(&mut self, env: &mut Env<'l>, xs: &'l [Expr]) -> Halted<'l, Vec<Value<'l>>> {
        xs.iter().map(|x| self.eval(env, x)).collect()
    }

    fn eval_opt(&mut self, env: &mut Env<'l>, xs: &'l [Option<Expr>]) -> Halted<'l, Vec<Option<Value<'l>>>> {
        let mut out = Vec::with_capacity(xs.len());
        for x in xs {
            out.push(match x {
                Some(e) => Some(self.eval(env, e)?),
                None => None,
            });
        }
        Ok(out)
    }

    pub(crate) fn truth(&mut self, env: &mut Env<'l>, e: &'l Expr) -> Halted<'l, bool> {
        match self.eval(env, e)? {
            Value::Bool(b) => Ok(b),
            _ => Err(mismatch(e.span, "a condition is a Bool")),
        }
    }

    pub fn eval(&mut self, env: &mut Env<'l>, e: &'l Expr) -> Halted<'l, Value<'l>> {
        self.tick(e.span)?;
        let v = self
            .nest(Some(e.span), |m| m.eval_kind(env, e))
            .inspect_err(|halt| self.ends_at(e.span, halt, matches!(e.kind, ExprKind::Fail { .. })))?;
        if let ExprKind::Interp(_) | ExprKind::Prim { .. } = &e.kind {
            self.pay(&v, e.span)?;
        }
        self.got_past(e.span);
        Ok(v)
    }

    pub(super) fn eval_kind(&mut self, env: &mut Env<'l>, e: &'l Expr) -> Halted<'l, Value<'l>> {
        let span = e.span;
        match &e.kind {
            ExprKind::Unit => Ok(Value::Unit),
            ExprKind::Bool(b) => Ok(Value::Bool(*b)),
            ExprKind::Int(n) if e.ty == LTy::Regex => {
                let pattern = usize::try_from(*n).ok().and_then(|n| self.lir.patterns.get(n));
                pattern.map(Value::Regex).ok_or_else(|| mismatch(span, "no pattern of the program"))
            }
            ExprKind::Int(n) => self.dressed(Value::Int(*n), &e.ty, span),
            ExprKind::Float(x) => self.dressed(Value::Float(*x), &e.ty, span),
            ExprKind::Text(t) => self.dressed(Value::text(t), &e.ty, span),
            ExprKind::Bytes(b) => Ok(Value::Bytes(b.as_slice().into())),
            ExprKind::Interp(parts) => {
                let mut s = String::new();
                for p in parts {
                    match p {
                        Part::Lit(l) => s.push_str(l),
                        Part::Show(x) => {
                            let v = self.eval(env, x)?;
                            s.push_str(&interpolate(self.lir, &v));
                            room::cost(s.len(), true).map_err(|why| too_large(x.span, why))?;
                        }
                    }
                }
                Ok(Value::text(&s))
            }
            ExprKind::Local(n) => {
                #[cfg(test)]
                if self.last.as_ref().is_some_and(|last| last.is_last(e)) {
                    return env.take(n).ok_or_else(|| runtime(span, format!("`{n}` has no value here")));
                }
                env.get(n).cloned().ok_or_else(|| runtime(span, format!("`{n}` has no value here")))
            }
            ExprKind::Const(c) => self.constant(*c),
            ExprKind::State(s) => self.state(*s, span),
            ExprKind::Variant { ty, tag } => Ok(Value::Variant(*ty, *tag, Rc::new(Vec::new()))),
            ExprKind::Some(x) => {
                let v = self.eval(env, x)?;
                Ok(self.some(v))
            }
            ExprKind::None => Ok(self.none()),
            ExprKind::Construct { ty, tag, args } => {
                let vals = self.eval_opt(env, args)?;
                let fields = match (&self.lir.ty(*ty).def, tag) {
                    (TypeDef::Record { fields }, None) => fields,
                    (TypeDef::Sum { variants }, Some(t)) => match variants.get(*t as usize) {
                        Some(v) => &v.fields,
                        None => return Err(runtime(span, "no such variant")),
                    },
                    _ => return Err(runtime(span, "not a constructor")),
                };
                let mut out = Vec::with_capacity(fields.len());
                for (f, v) in fields.iter().zip(vals) {
                    let v = match v {
                        Some(v) => v,
                        None => match &f.default {
                            Some(d) => self.eval(&mut Env::default(), d)?,
                            None => return Err(runtime(span, format!("missing field `{}`", f.name))),
                        },
                    };
                    self.check_field(f, &v, span)?;
                    out.push(v);
                }
                match tag {
                    Some(t) => Ok(Value::Variant(*ty, *t, Rc::new(out))),
                    None => Ok(Value::Record(*ty, Rc::new(out))),
                }
            }
            ExprKind::CallFn { func, args } => {
                let vals = self.eval_opt(env, args)?;
                self.call_fn(*func, vals)
            }
            ExprKind::CallRule { rule, args } => {
                let vals = self.eval_opt(env, args)?;
                self.call_rule(*rule, vals)
            }
            ExprKind::Effect { handler, op, name, args } => {
                let vals = self.eval_all(env, args)?;
                self.send(*handler, *op, name, vals, span)
            }
            ExprKind::EffectRead { handler, op, name } => self.send(*handler, *op, name, Vec::new(), span),
            ExprKind::Prim { op, args, .. } => self.prim(env, *op, args, &e.ty, span),
            ExprKind::Lambda(l) => {
                let mut captured = Vec::with_capacity(l.captures.len());
                for (n, _) in &l.captures {
                    let v = env.get(n).cloned().ok_or_else(|| runtime(span, format!("`{n}` has no value here")))?;
                    captured.push((Rc::from(n.as_str()), v));
                }
                Ok(Value::Func(Rc::new(Closure { lambda: l, captured })))
            }
            ExprKind::CallLambda { callee, args } => {
                let f = self.eval(env, callee)?;
                let vals = self.eval_all(env, args)?;
                self.apply(&f, vals, span)
            }
            ExprKind::Field { recv, index, .. } => match self.eval(env, recv)? {
                Value::Record(_, fs) => fs.get(*index as usize).cloned().ok_or_else(|| runtime(span, "no such field")),
                _ => Err(runtime(span, "a field of a value that is not a record")),
            },
            ExprKind::VariantField { recv, name, by_tag, .. } => match self.eval(env, recv)? {
                Value::Variant(_, tag, fs) => by_tag
                    .get(tag as usize)
                    .copied()
                    .flatten()
                    .and_then(|i| fs.get(i as usize).cloned())
                    .ok_or_else(|| mismatch(span, format!("this variant has no `{name}`"))),
                _ => Err(runtime(span, "a field of a value that is not a sum")),
            },
            ExprKind::WorldState { recv, state } => match self.eval(env, recv)? {
                Value::World(w) => w.states.get(state.index()).cloned().ok_or_else(|| runtime(span, "no such state")),
                _ => Err(runtime(span, "a state of a value that is not a world")),
            },
            ExprKind::EventArg { recv, name, by_rule } => match self.eval(env, recv)? {
                Value::Event(ev) => by_rule
                    .iter()
                    .find(|(r, _)| *r == ev.rule)
                    .and_then(|(_, i)| *i)
                    .and_then(|i| ev.args.get(i as usize).cloned())
                    .ok_or_else(|| mismatch(span, format!("the event has no argument `{name}`"))),
                _ => Err(runtime(span, "an argument of a value that is not an event")),
            },
            ExprKind::With { recv, ty, changes } => {
                let r = self.eval(env, recv)?;
                let mut vals = Vec::new();
                for (i, x) in changes {
                    vals.push((*i, self.eval(env, x)?));
                }
                let Value::Record(t, fs) = r else { return Err(runtime(span, "`.with` needs a record")) };
                let TypeDef::Record { fields } = &self.lir.ty(*ty).def else {
                    return Err(runtime(span, "not a record type"));
                };
                let mut fs = (*fs).clone();
                for (i, v) in vals {
                    self.check_field(&fields[i as usize], &v, span)?;
                    fs[i as usize] = v;
                }
                Ok(Value::Record(t, Rc::new(fs)))
            }
            ExprKind::Is { value, pat } => {
                let v = self.eval(env, value)?;
                self.is(env, &v, pat).map(Value::Bool)
            }
            ExprKind::If { cond, then, els } => {
                let way = if self.truth(env, cond)? { then } else { els };
                self.notes.premise(way.span, true);
                self.eval(env, way)
            }
            ExprKind::Logic { op, left, right } => self.logic(env, *op, left, right, Self::truth).map(Value::Bool),
            ExprKind::Compare { first, links } => self.compare(env, first, links, |_, _, _, _| ()).map(Value::Bool),
            ExprKind::Else { value, fallback, unwrap } => match self.eval(env, value) {
                Ok(Value::Variant(t, tag, fields)) if *unwrap && t == self.lir.option_type => {
                    if tag == spec_lang_ir::SOME_TAG {
                        Ok(fields.first().cloned().unwrap_or(Value::Unit))
                    } else {
                        self.eval(env, fallback)
                    }
                }
                Ok(v) => Ok(v),
                Err(Halt::Fail(_)) => {
                    self.handled();
                    self.eval(env, fallback)
                }
                Err(h) => Err(h),
            },
            ExprKind::Fail { name, args, .. } => {
                let data = self.eval_all(env, args)?;
                Err(Halt::Fail(Rc::new(Failure { name: name.clone(), data })))
            }
            ExprKind::Match { scrutinee, arms } => {
                let v = self.eval(env, scrutinee)?;
                for arm in arms {
                    let mark = env.mark();
                    let hit = self.matches(env, &v, &arm.pat);
                    if hit? {
                        self.notes.premise(arm.value.span, true);
                        let r = self.eval(env, &arm.value);
                        env.truncate(mark);
                        return r;
                    }
                    env.truncate(mark);
                }
                Err(runtime(span, format!("no arm matches {}", said(self.lir, self.lir.labels.at(scrutinee.span), &v))))
            }
            ExprKind::Block(b) => match self.exec_block(env, b)? {
                Flow::Return(v) => Ok(v),
                Flow::Normal => Ok(Value::Unit),
            },
            ExprKind::Hole(h) => Err(Halt::Blocked(Box::new(
                Diag::new(spec_lang_diag::Severity::Failure, "F-BLOCKED", format!("reached ?{h}")).with_span(span),
            ))),
            ExprKind::Tuple(xs) => Ok(Value::Tuple(Rc::new(self.eval_all(env, xs)?))),
            ExprKind::List(xs) => Ok(Value::list(self.eval_all(env, xs)?)),
            ExprKind::SetOf(xs) => {
                Ok(Value::Set(Rc::new(self.eval_all(env, xs)?.into_iter().collect::<BTreeSet<_>>())))
            }
            ExprKind::MapOf(pairs) => {
                let mut m = BTreeMap::new();
                for (k, v) in pairs {
                    let k = self.eval(env, k)?;
                    let v = self.eval(env, v)?;
                    m.insert(k, v);
                }
                Ok(Value::Map(Table::from(m)))
            }
            ExprKind::Range { lo, hi, inclusive } => {
                let lo = self.eval(env, lo)?;
                let hi = self.eval(env, hi)?;
                Ok(Value::Range(Rc::new(Bounds { lo, hi, inclusive: *inclusive })))
            }
            ExprKind::Emit { .. } | ExprKind::Start { .. } => Err(unsupported(e)),
            ExprKind::TryCall(call) => {
                let (tag, v) = match self.eval(env, call) {
                    Ok(v) => (spec_lang_ir::OK_TAG, v),
                    Err(Halt::Fail(f)) => {
                        self.handled();
                        (spec_lang_ir::ERR_TAG, Value::Failure(f))
                    }
                    Err(stopped) => return Err(stopped),
                };
                Ok(Value::Variant(self.lir.result_type, tag, Rc::new(vec![v])))
            }
            ExprKind::Step { .. }
            | ExprKind::Await { .. }
            | ExprKind::Look { .. }
            | ExprKind::All { .. }
            | ExprKind::Race { .. } => self.task_node(env, e),
            ExprKind::Engine { .. } => self.kernel_node(env, e),
            ExprKind::Liveness { trace, here, within, pred } => {
                self.liveness(env, [trace, pred], here.as_deref(), within.as_deref(), span)
            }
            ExprKind::Project { value, path } => {
                let v = self.eval(env, value)?;
                at(&v, path).ok_or_else(|| mismatch(span, "a part that this value does not have"))
            }
            ExprKind::Cast(x) => {
                let x = self.eval(env, x)?;
                self.dressed(x.bare(), &e.ty, span)
            }
            ExprKind::ToData(_) | ExprKind::FromData { .. } | ExprKind::Iter { .. } => Err(unsupported(e)),
        }
    }

    /// `v.is(pat)`: what the pattern names does not outlive it.
    pub(super) fn is(&mut self, env: &mut Env<'l>, v: &Value<'l>, pat: &'l Pat) -> Halted<'l, bool> {
        let mark = env.mark();
        let m = self.matches(env, v, pat);
        env.truncate(mark);
        m
    }

    /// `of` says whether an operand holds.
    pub(super) fn logic(
        &mut self,
        env: &mut Env<'l>,
        op: Logic,
        left: &'l Expr,
        right: &'l Expr,
        mut of: impl FnMut(&mut Self, &mut Env<'l>, &'l Expr) -> Halted<'l, bool>,
    ) -> Halted<'l, bool> {
        let l = of(self, env, left)?;
        if op == Logic::Implies {
            self.notes.premise(left.span, l);
        }
        Ok(match op {
            Logic::And => l && of(self, env, right)?,
            Logic::Or => l || of(self, env, right)?,
            Logic::Implies => !l || of(self, env, right)?,
        })
    }

    /// `see` is told of each link that was asked: its sign, its sides, whether it holds.
    pub(super) fn compare(
        &mut self,
        env: &mut Env<'l>,
        first: &'l Expr,
        links: &'l [(Prim, Expr)],
        mut see: impl FnMut(Prim, (Span, &Value<'l>), (Span, &Value<'l>), bool),
    ) -> Halted<'l, bool> {
        let (mut left, mut at) = (self.eval(env, first)?, first.span);
        for (op, x) in links {
            let right = self.eval(env, x)?;
            // `x in c`: a containment primitive takes the collection first.
            let args = match op.is_containment() {
                true => vec![right.clone(), left.clone()],
                false => vec![left.clone(), right.clone()],
            };
            let held = match self.apply_prim(*op, args, x.span)? {
                Value::Bool(b) => b,
                _ => return Err(runtime(x.span, "a comparison gave no Bool")),
            };
            see(*op, (at, &left), (x.span, &right), held);
            if !held {
                return Ok(false);
            }
            (left, at) = (right, x.span);
        }
        Ok(true)
    }

    /// `x`, a number or a text, as a `ty`; one that its word or the calendar does not hold breaks the claim that a type is.
    pub(crate) fn dressed(&self, x: Value<'l>, ty: &LTy, span: Span) -> Halted<'l, Value<'l>> {
        let no = if *ty == LTy::Date { "the calendar has no such day" } else { "the number does not fit its width" };
        x.dressed(ty).ok_or_else(|| Diag::error("E-CLAIM", span, no).into())
    }

    pub(crate) fn check_field(&mut self, f: &crate::program::Field, v: &Value<'l>, span: Span) -> Halted<'l, ()> {
        if let Some(reason) = self.conform(v, &f.check, crate::program::set_of(&f.labels))? {
            return Err(Diag::error("E-CLAIM", span, format!("field `{}`: {reason}", f.name)).into());
        }
        Ok(())
    }

    /// Call a function value.
    pub(crate) fn apply(&mut self, f: &Value<'l>, args: Vec<Value<'l>>, span: Span) -> Halted<'l, Value<'l>> {
        let Value::Func(c) = f else { return Err(runtime(span, "not a function")) };
        let lam = c.lambda;
        if lam.params.len() != args.len() {
            return Err(runtime(span, "a function called with the wrong number of arguments"));
        }
        let mut env = Env { vars: c.captured.clone() };
        for ((n, _), a) in lam.params.iter().zip(args) {
            env.push(n, a);
        }
        match &lam.body {
            LambdaBody::Expr(x) => self.eval(&mut env, x),
            LambdaBody::Block(b) => match self.exec_block(&mut env, b)? {
                Flow::Return(v) => Ok(v),
                Flow::Normal => Ok(Value::Unit),
            },
        }
    }

    /// Run a compiled pattern; bindings are pushed on `env`.
    pub(crate) fn matches(&mut self, env: &mut Env<'l>, v: &Value<'l>, p: &'l Pat) -> Halted<'l, bool> {
        for step in &p.steps {
            match step {
                PatStep::Tag { path, ty, tag } => match at(v, path) {
                    Some(Value::Variant(t, g, _)) if t == *ty && g == *tag => {}
                    _ => return Ok(false),
                },
                PatStep::Event { path, rule } => match at(v, path) {
                    Some(Value::Event(e)) if e.rule == *rule => {}
                    _ => return Ok(false),
                },
                PatStep::Error { path, name } => match at(v, path) {
                    Some(Value::Failure(f)) if f.name == *name => {}
                    _ => return Ok(false),
                },
                PatStep::Equals { path, value } => {
                    let x = self.eval(env, value)?;
                    if at(v, path).as_ref() != Some(&x) {
                        return Ok(false);
                    }
                }
                PatStep::Within { path, lo, hi, inclusive, .. } => {
                    let ends = (self.eval(env, lo)?, self.eval(env, hi)?);
                    let (Some(Value::Int(n)), (Value::Int(from), Value::Int(to))) = (at(v, path), ends) else {
                        return Err(Diag::unsupported(lo.span, "a pattern that is a range of other than Int").into());
                    };
                    if n < from || n > to || (n == to && !inclusive) {
                        return Ok(false);
                    }
                }
                PatStep::Never => return Ok(false),
                PatStep::Bind { name, path, .. } => match at(v, path) {
                    Some(x) => env.push(name, x),
                    None => return Ok(false),
                },
            }
        }
        Ok(true)
    }
}

/// A node the evaluator does not run.
pub(super) fn unsupported<'l>(e: &Expr) -> Halt<'l> {
    Diag::unsupported(e.span, crate::pending::name(&e.kind)).into()
}

/// The part of `v` a path names, if `v` has it.
fn at<'l>(v: &Value<'l>, path: &[PathStep]) -> Option<Value<'l>> {
    let mut cur = v.clone();
    for s in path {
        cur = match (s, &cur) {
            (PathStep::VariantField { ty, tag, index }, Value::Variant(t, g, fs)) if t == ty && g == tag => {
                fs.get(*index as usize)?.clone()
            }
            (PathStep::Field { ty, index }, Value::Record(t, fs)) if t == ty => fs.get(*index as usize)?.clone(),
            (PathStep::ErrorData(i), Value::Failure(f)) => f.data.get(*i as usize)?.clone(),
            (PathStep::TupleItem(i), Value::Tuple(xs)) => xs.get(*i as usize)?.clone(),
            (PathStep::EventArg { rule, index }, Value::Event(e)) if e.rule == *rule => {
                e.args.get(*index as usize)?.clone()
            }
            _ => return None,
        };
    }
    Some(cur)
}
