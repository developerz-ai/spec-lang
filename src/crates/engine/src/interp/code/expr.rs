//! Expressions as closures. Where one is not here, the whole body is the tree's ([`Maker::leaves`]).

use super::make::{Branch, Held, Made, Maker};
use super::number::{Num, compared, holds};
use super::{Op, Ran, Stop, ran};
use crate::display::interpolate;
use crate::error::Halt;
use crate::eval::{Env, literal};
use crate::interp::Interp;
use crate::value::{Closure, Failure, RangeValue, Value};
use spec_lang_ir::num::Num as Written;
use spec_lang_ir::*;
use spec_lang_types::{ElseKind, Member, Type};
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// One part further into a value.
enum Further {
    Record(TypeId, usize),
    Variant(TypeId, Rc<[Option<u32>]>),
    /// A state of a world.
    State(StateId),
    /// The argument that an event of each rule has here.
    Argument(Rc<[(RuleId, Option<u32>)]>),
    Event,
    Reply,
    Before,
    After,
}

impl Further {
    fn of(member: &Member, name: &str) -> Option<Further> {
        match member {
            Member::WorldState(s) => Some(Further::State(*s)),
            Member::EventArg { by_rule } => Some(Further::Argument(by_rule.as_slice().into())),
            Member::Trace => match name {
                "event" => Some(Further::Event),
                "reply" => Some(Further::Reply),
                "before" => Some(Further::Before),
                "after" => Some(Further::After),
                _ => None,
            },
            Member::Field { ty, index } => Some(Further::Record(*ty, *index as usize)),
            Member::VariantField { ty, by_tag } => Some(Further::Variant(*ty, by_tag.as_slice().into())),
            _ => None,
        }
    }

    fn part<'v>(&self, v: &'v Value) -> Ran<&'v Value> {
        let part = match (self, v) {
            (Further::Record(ty, i), Value::Record(t, xs)) if t == ty => xs.get(*i),
            (Further::Variant(ty, by_tag), Value::Variant(t, tag, xs)) if t == ty => {
                by_tag.get(*tag as usize).copied().flatten().and_then(|i| xs.get(i as usize))
            }
            (Further::State(s), Value::World(w)) => w.world.states.get(s.index()),
            (Further::Argument(by_rule), Value::Event(event)) => event
                .rule()
                .and_then(|rule| by_rule.iter().find(|(r, _)| *r == rule)?.1)
                .and_then(|i| event.args.get(i as usize)),
            (Further::Event, Value::Step(step)) => Some(&step.event),
            (Further::Reply, Value::Step(step)) => Some(&step.reply),
            (Further::Before, Value::Step(step)) => Some(&step.before),
            (Further::After, Value::Step(step)) => Some(&step.after),
            _ => None,
        };
        part.ok_or(Stop::Trouble)
    }
}

/// Where a value stands: a local or a state, and the parts that lead to it.
struct Stands {
    root: Root,
    path: Vec<Further>,
}

enum Root {
    Local(usize),
    State(StateId),
}

impl Stands {
    fn look<'v>(&self, it: &'v Interp<'_>) -> Ran<&'v Value> {
        let root = match self.root {
            Root::Local(slot) => it.local(slot),
            Root::State(s) => it.world.states.get(s.index()).ok_or(Stop::Trouble)?,
        };
        self.path.iter().try_fold(root, |v, into| into.part(v))
    }
}

/// `if`: what decides, the steps up to there, the two ways.
fn choice<T: 'static>(cond: Op<bool>, mut then: Branch<T>, mut els: Branch<T>, before: u64) -> Op<T> {
    then.start += before;
    els.start += before;
    Box::new(move |it| if cond(it)? { then.run(it) } else { els.run(it) })
}

impl<'p> Maker<'p> {
    pub(super) fn expr(&mut self, e: &'p Expr) -> Made {
        self.owes(1);
        match self.deeper(|m| m.kind(e)) {
            Some(made) => self.paid(e, made),
            None => Made::Value(self.leaves()),
        }
    }

    /// What is made of whole texts and collections is paid by its size, as in the tree. No other type has any.
    fn paid(&self, e: &Expr, made: Made) -> Made {
        let has_size = |t: &Type| matches!(t, Type::Text | Type::Bytes | Type::List(_) | Type::Set(_) | Type::Map(..));
        let is_put_together = matches!(e.kind, ExprKind::Interp(_) | ExprKind::Binary(..) | ExprKind::Method { .. });
        let op = match made {
            Made::Value(op) if is_put_together && self.typed.ty(e).is_none_or(has_size) => op,
            made => return made,
        };
        let span = e.span;
        Made::Value(Box::new(move |it| {
            let v = op(it)?;
            it.pay(&v, span).map_err(|_| Stop::Trouble)?;
            Ok(v)
        }))
    }

    /// `None` of a form that has no closure.
    fn kind(&mut self, e: &'p Expr) -> Option<Made> {
        let here = self.level;
        Some(match &e.kind {
            ExprKind::Unit => is(Value::Unit),
            ExprKind::Bool(b) => {
                let b = *b;
                Made::Bool(Box::new(move |_| Ok(b)))
            }
            ExprKind::Int(n) if matches!(self.typed.ty(e), None | Some(Type::Int(_))) => Made::Int(Num::Is(*n)),
            ExprKind::Int(n) => self.number(e, Written::from(*n)),
            ExprKind::Num(n) => self.number(e, n.clone()),
            ExprKind::Text(t) => is(Value::text(t)),
            ExprKind::Lit(l) => is(literal(l)),
            ExprKind::Variant { ty, tag } => is(Value::Variant(*ty, *tag, self.nothing.clone())),
            ExprKind::Local(name) => {
                let slot = self.place(*name)?;
                if self.is_int(e) {
                    Made::Int(Num::Slot(slot))
                } else {
                    self.standing(e, Stands { root: Root::Local(slot), path: Vec::new() })
                }
            }
            ExprKind::State(s) => self.standing(e, Stands { root: Root::State(*s), path: Vec::new() }),
            ExprKind::Const(c) => {
                let (c, kept) = (*c, OnceCell::new());
                self.held(e, move |it| {
                    if it.is_read(c)
                        && let Some(v) = kept.get()
                    {
                        return Ok(Value::clone(v));
                    }
                    let v = it.aloud(here, |it| it.constant(c)).map_err(|_| Stop::Trouble)?;
                    Ok(kept.get_or_init(|| v).clone())
                })
            }
            ExprKind::Interp(parts) => {
                let parts: Vec<Result<Rc<str>, Op<Value>>> = parts
                    .iter()
                    .map(|part| match part {
                        InterpPart::Lit(text) => Ok(text.as_str().into()),
                        InterpPart::Expr(x) => Err(self.get(x)),
                    })
                    .collect();
                Made::Value(Box::new(move |it| {
                    let mut text = String::new();
                    for part in &parts {
                        match part {
                            Ok(written) => text.push_str(written),
                            Err(op) => {
                                let v = op(it)?;
                                text.push_str(&interpolate(it.prog, &v));
                            }
                        }
                    }
                    Ok(Value::text(&text))
                }))
            }
            ExprKind::Call { callee, targs, args } => return self.call(e, *callee, targs, args),
            ExprKind::Method { recv, name, args } => return self.method(e, recv, *name, args),
            ExprKind::Prop { recv, name } => return self.prop(e, recv, *name),
            ExprKind::Index { recv, key } => {
                let (of, key) = (self.get::<Value>(recv), self.get::<Value>(key));
                let (steps, span) = (self.owes_all(), e.span);
                self.held(e, move |it| {
                    let (of, key) = (of(it)?, key(it)?);
                    it.charge(steps)?;
                    ran(it.index(&of, &key, span))
                })
            }
            ExprKind::With { recv, fields } => return self.with(e, recv, fields),
            ExprKind::Is { value, pattern, .. } => {
                let v = self.get::<Value>(value);
                let steps = self.so_far();
                let pattern = self.pattern(pattern);
                Made::Bool(Box::new(move |it| {
                    let v = v(it)?;
                    it.charge(steps)?;
                    pattern(it, &v)
                }))
            }
            ExprKind::Unary(UnOp::Not, x) => {
                let x = self.get::<bool>(x);
                Made::Bool(Box::new(move |it| Ok(!x(it)?)))
            }
            ExprKind::Unary(UnOp::Neg, x) if self.is_int(x) => {
                let x = self.get::<i128>(x);
                Made::Int(Num::Op(Box::new(move |it| x(it)?.checked_neg().ok_or(Stop::Trouble))))
            }
            ExprKind::Unary(UnOp::Pos, x) if self.is_int(x) => Made::Int(self.whole(x)),
            ExprKind::Unary(op, x) => {
                let x = self.get::<Value>(x);
                let (steps, op, span) = (self.owes_all(), *op, e.span);
                Made::Value(Box::new(move |it| {
                    let x = x(it)?;
                    it.charge(steps)?;
                    ran(it.unary(op, x, span))
                }))
            }
            ExprKind::Binary(op @ (BinOp::And | BinOp::Or | BinOp::Implies), l, r) => {
                let (scope, premise) = (self.scope(), (*op == BinOp::Implies).then_some(l.span));
                let l = self.get::<bool>(l);
                let before = self.so_far();
                let r = self.apart(|m| m.get::<bool>(r));
                if premise.is_some() {
                    self.leave(scope);
                }
                let (decides, gives) = match op {
                    BinOp::And => (false, false),
                    BinOp::Or => (true, true),
                    _ => (false, true),
                };
                Made::Bool(Box::new(move |it| {
                    let l = l(it)?;
                    it.charge(before)?;
                    if let Some(at) = premise {
                        it.premise(at, l);
                    }
                    if l == decides { Ok(gives) } else { r.run(it) }
                }))
            }
            ExprKind::Binary(op, l, r) if self.is_int(l) && self.is_int(r) => Made::Int(self.arith(*op, l, r)),
            ExprKind::Binary(op, l, r) => {
                let (a, b) = (self.get::<Value>(l), self.get::<Value>(r));
                let (steps, op, span) = (self.owes_all(), *op, e.span);
                self.held(e, move |it| {
                    let (a, b) = (a(it)?, b(it)?);
                    it.charge(steps)?;
                    ran(it.arith(op, a, b, span))
                })
            }
            ExprKind::Compare(first, rest) => Made::Bool(self.compare(first, rest)),
            ExprKind::Range { lo, hi, inclusive } if self.is_int(lo) && self.is_int(hi) => {
                let (lo, hi, inclusive) = (self.get::<i128>(lo), self.get::<i128>(hi), *inclusive);
                Made::Value(Box::new(move |it| {
                    let (lo, hi) = (Value::Int(lo(it)?), Value::Int(hi(it)?));
                    Ok(Value::Range(Rc::new(RangeValue { lo, hi, inclusive })))
                }))
            }
            ExprKind::Range { lo, hi, inclusive } => {
                let (lo, hi, inclusive) = (self.get::<Value>(lo), self.get::<Value>(hi), *inclusive);
                let (steps, span) = (self.owes_all(), e.span);
                Made::Value(Box::new(move |it| {
                    let (lo, hi) = (lo(it)?, hi(it)?);
                    it.charge(steps)?;
                    ran(it.range(lo, hi, inclusive, span))
                }))
            }
            ExprKind::Tuple(xs) => {
                let xs = self.all(xs);
                Made::Value(Box::new(move |it| Ok(Value::Tuple(parts(it, &xs)?))))
            }
            ExprKind::List(xs) => {
                let is_array = matches!(self.typed.ty(e), Some(Type::Array(..)));
                let xs = self.all(xs);
                Made::Value(Box::new(move |it| {
                    let xs: Vec<Value> = xs.iter().map(|x| x(it)).collect::<Ran<_>>()?;
                    Ok(if is_array { Value::Array(Rc::new(xs)) } else { Value::list(xs) })
                }))
            }
            ExprKind::SetOf(xs) => {
                let xs = self.all(xs);
                Made::Value(Box::new(move |it| {
                    let xs: BTreeSet<Value> = xs.iter().map(|x| comparable(x(it)?)).collect::<Ran<_>>()?;
                    Ok(Value::Set(Rc::new(xs)))
                }))
            }
            ExprKind::MapOf(pairs) => {
                let pairs: Vec<_> = pairs.iter().map(|(k, v)| (self.get::<Value>(k), self.get::<Value>(v))).collect();
                Made::Value(Box::new(move |it| {
                    let mut map = BTreeMap::new();
                    for (k, v) in &pairs {
                        let k = comparable(k(it)?)?;
                        map.insert(k, v(it)?);
                    }
                    Ok(Value::Map(Rc::new(map)))
                }))
            }
            ExprKind::If { cond, then, els } if self.is_int(e) => i128::made(self.choose(cond, then, els)),
            ExprKind::If { cond, then, els } if self.is_bool(e) => bool::made(self.choose(cond, then, els)),
            ExprKind::If { cond, then, els } => Value::made(self.choose(cond, then, els)),
            ExprKind::Else { value, fallback } => {
                let kind = self.typed.else_kind(e).unwrap_or(ElseKind::Handle);
                if self.is_int(e) {
                    i128::made(self.otherwise(value, fallback, kind))
                } else if self.is_bool(e) {
                    bool::made(self.otherwise(value, fallback, kind))
                } else {
                    Value::made(self.otherwise(value, fallback, kind))
                }
            }
            ExprKind::Match { scrutinee, arms } => {
                if self.is_int(e) {
                    i128::made(self.arms(scrutinee, arms))
                } else if self.is_bool(e) {
                    bool::made(self.arms(scrutinee, arms))
                } else {
                    Value::made(self.arms(scrutinee, arms))
                }
            }
            ExprKind::Block(b) => {
                let run = self.block(b);
                self.held(e, move |it| if run(it)? { Ok(it.take_gave()) } else { Ok(Value::Unit) })
            }
            ExprKind::Premise(x) => {
                let (x, after) = (self.get::<bool>(x), self.so_far());
                Made::Bool(Box::new(move |it| Ok(caught(it, &x, after)?.unwrap_or(false))))
            }
            ExprKind::TryCall(x) => {
                let (x, after) = (self.get::<Value>(x), self.so_far());
                Made::Value(Box::new(move |it| {
                    let result = caught(it, &x, after)?.map_err(Halt::Fail);
                    it.reply(&result).ok_or(Stop::Trouble)
                }))
            }
            ExprKind::Fail(f) => return self.fail(f),
            ExprKind::Lambda(id) => {
                let (lambda, locals) = (*id, self.locals().to_vec());
                Made::Value(Box::new(move |it| {
                    let captured = locals.iter().map(|(name, slot)| (*name, it.local(*slot).clone())).collect();
                    let (targs, olds) = (Vec::new(), Vec::new());
                    Ok(Value::Func(Rc::new(Closure { lambda, captured: Rc::new(captured), targs, olds })))
                }))
            }
            _ => return None,
        })
    }

    /// A number that is no plain `Int`.
    fn number(&mut self, e: &Expr, n: Written) -> Made {
        let (steps, at) = (self.owes_all(), shell(e));
        self.held(e, move |it| {
            it.charge(steps)?;
            ran(it.number(&at, &n))
        })
    }

    /// `fail Taken(n)`.
    fn fail(&mut self, f: &'p spec_lang_ir::Failure) -> Option<Made> {
        let data = match f.error.ty.map(|t| &self.prog.ty(t).def) {
            Some(TypeDef::Record(fields)) if !f.args.is_empty() => self.fields(fields, &[], &f.args)?,
            _ => self.given(vec![None; f.args.len()], &f.args)?.together(),
        };
        let (steps, name, ty) = (self.owes_all(), f.error.name.clone(), f.error.ty);
        Some(Made::Value(Box::new(move |it| {
            let data = data(it)?.to_vec();
            it.charge(steps)?;
            Err(Stop::Fail(Rc::new(Failure { name: name.clone(), ty, data })))
        })))
    }

    /// What `op` gives, which is the value of `e`.
    pub(super) fn held(&self, e: &Expr, op: impl Fn(&mut Interp<'_>) -> Ran<Value> + 'static) -> Made {
        if self.is_int(e) {
            Made::Int(Num::Op(Box::new(move |it| i128::of(op(it)?))))
        } else if self.is_bool(e) {
            Made::Bool(Box::new(move |it| bool::of(op(it)?)))
        } else {
            Made::Value(Box::new(op))
        }
    }

    /// The value of `e`, which stands there already.
    fn standing(&self, e: &Expr, at: Stands) -> Made {
        if self.is_int(e) {
            return Made::Int(Num::Op(Box::new(move |it| match at.look(it)? {
                Value::Int(n) => Ok(*n),
                _ => Err(Stop::Trouble),
            })));
        }
        if self.is_bool(e) {
            return Made::Bool(Box::new(move |it| match at.look(it)? {
                Value::Bool(b) => Ok(*b),
                _ => Err(Stop::Trouble),
            }));
        }
        Made::Value(Box::new(move |it| at.look(it).cloned()))
    }

    pub(super) fn all(&mut self, xs: &'p [Expr]) -> Vec<Op<Value>> {
        xs.iter().map(|x| self.get(x)).collect()
    }

    /// Where `e` stands, if it is a local or a field of one. Its steps are owed then.
    fn stands(&mut self, e: &Expr) -> Option<Stands> {
        match &e.kind {
            ExprKind::Local(name) => {
                let slot = self.place(*name)?;
                self.owes(1);
                self.needs(1);
                Some(Stands { root: Root::Local(slot), path: Vec::new() })
            }
            ExprKind::State(s) => {
                self.owes(1);
                self.needs(1);
                Some(Stands { root: Root::State(*s), path: Vec::new() })
            }
            ExprKind::Prop { recv, name } => {
                let into = Further::of(self.typed.member(e)?, name)?;
                let mut at = self.deeper(|m| m.stands(recv))?;
                self.owes(1);
                at.path.push(into);
                Some(at)
            }
            _ => None,
        }
    }

    fn prop(&mut self, e: &'p Expr, recv: &'p Expr, name: Name) -> Option<Made> {
        let on = self.typed.ty(recv)?;
        let into = self.typed.member(e).and_then(|member| Further::of(member, &name));
        if matches!(on, Type::World(_)) && into.is_none() {
            return None;
        }
        if let Some(mut at) = self.stands(recv) {
            if let Some(into) = into {
                at.path.push(into);
                return Some(self.standing(e, at));
            }
            if name == "size" && self.is_int(e) {
                let span = e.span;
                return Some(Made::Int(Num::Op(Box::new(move |it| match size(at.look(it)?) {
                    Some(n) => Ok(n),
                    None => {
                        let of = at.look(it)?.clone();
                        i128::of(ran(it.prop(of, name, span))?)
                    }
                }))));
            }
            let (steps, span) = (self.owes_all(), e.span);
            return Some(self.held(e, move |it| {
                let of = at.look(it)?.clone();
                it.charge(steps)?;
                ran(it.prop(of, name, span))
            }));
        }
        let of = self.get::<Value>(recv);
        if let Some(into) = into {
            return Some(self.held(e, move |it| into.part(&of(it)?).cloned()));
        }
        let (steps, span) = (self.owes_all(), e.span);
        Some(self.held(e, move |it| {
            let of = of(it)?;
            it.charge(steps)?;
            ran(it.prop(of, name, span))
        }))
    }

    fn choose<T: Held + 'static>(&mut self, cond: &'p Expr, then: &'p Expr, els: &'p Expr) -> Op<T> {
        let scope = self.scope();
        let cond = self.get::<bool>(cond);
        let before = self.so_far();
        let (then, els) = (self.apart(|m| m.get(then)), self.apart(|m| m.get(els)));
        self.leave(scope);
        choice(cond, then, els, before)
    }

    fn otherwise<T: Held + 'static>(&mut self, value: &'p Expr, fallback: &'p Expr, kind: ElseKind) -> Op<T> {
        let v = self.get::<Value>(value);
        let after = self.so_far();
        let fallback = self.apart(|m| m.get::<T>(fallback));
        let option = self.prog.option_type;
        Box::new(move |it| match caught(it, &v, after)? {
            Ok(Value::Variant(t, SOME_TAG, xs)) if t == option && kind == ElseKind::Unwrap => {
                T::of(xs.first().cloned().unwrap_or(Value::Unit))
            }
            Ok(Value::Variant(t, NONE_TAG, _)) if t == option && kind != ElseKind::Handle => fallback.run(it),
            Ok(v) => T::of(v),
            Err(_) => fallback.run(it),
        })
    }

    fn arms<T: Held + 'static>(&mut self, scrutinee: &'p Expr, arms: &'p [Arm]) -> Op<T> {
        let v = self.get::<Value>(scrutinee);
        let before = self.so_far();
        let arms: Vec<_> = arms
            .iter()
            .map(|arm| {
                let scope = self.scope();
                let pattern = self.pattern(&arm.pattern);
                let value = self.apart(|m| m.get::<T>(&arm.value));
                self.leave(scope);
                (pattern, value)
            })
            .collect();
        Box::new(move |it| {
            let v = v(it)?;
            it.charge(before)?;
            for (pattern, value) in &arms {
                if pattern(it, &v)? {
                    return value.run(it);
                }
            }
            Err(Stop::Trouble)
        })
    }

    /// `a op b op c`: each link is asked only when those before it hold.
    fn compare(&mut self, first: &'p Expr, rest: &'p [(CmpOp, Expr)]) -> Op<bool> {
        if let [(op, right)] = rest {
            if *op != CmpOp::In && self.is_int(first) && self.is_int(right) {
                let (a, b) = (self.whole(first), self.whole(right));
                return compared(*op, a, b);
            }
            let a = self.get::<Value>(first);
            if let (CmpOp::In, ExprKind::Range { lo, hi, inclusive }) = (op, &right.kind)
                && self.is_int(first)
                && self.is_int(lo)
                && self.is_int(hi)
            {
                self.owes(1);
                let (lo, hi) = self.deeper(|m| (m.get::<i128>(lo), m.get::<i128>(hi)));
                let inclusive = *inclusive;
                return Box::new(move |it| {
                    let a = i128::of(a(it)?)?;
                    let (lo, hi) = (lo(it)?, hi(it)?);
                    Ok(lo <= a && if inclusive { a <= hi } else { a < hi })
                });
            }
            let b = self.get::<Value>(right);
            let (steps, link) = (self.owes_all(), Link { op: *op, span: right.span });
            return Box::new(move |it| {
                let (a, b) = (a(it)?, b(it)?);
                it.charge(steps)?;
                link.holds(it, &a, &b)
            });
        }
        let first = self.get::<Value>(first);
        let mut steps = self.so_far();
        let links: Vec<_> = rest
            .iter()
            .map(|(op, right)| {
                let mut b = self.apart(|m| {
                    let b = m.get::<Value>(right);
                    let steps = m.owes_all();
                    Box::new(move |it: &mut Interp<'_>| {
                        let b = b(it)?;
                        it.charge(steps)?;
                        Ok(b)
                    })
                });
                b.start += std::mem::take(&mut steps);
                (b, Link { op: *op, span: right.span })
            })
            .collect();
        Box::new(move |it| {
            let mut a = first(it)?;
            for (b, link) in &links {
                let b = b.run(it)?;
                if !link.holds(it, &a, &b)? {
                    return Ok(false);
                }
                a = b;
            }
            Ok(true)
        })
    }

    /// `f(a, b)`, `Row(a, b: c)`, `Some(a)`, `u8(n)`.
    fn call(&mut self, e: &'p Expr, callee: Callee, targs: &[TyArg], args: &'p Args) -> Option<Made> {
        let none = Env::default();
        let targs = match callee {
            _ if !targs.is_empty() => none.args(targs),
            Callee::Fn(_) => none.found(self.typed.inst(e)),
            _ => match self.typed.ty(e) {
                Some(Type::Named(_, args)) => none.found(args),
                _ => Vec::new(),
            },
        };
        let prog = self.prog;
        let made = match callee {
            Callee::Fn(f) if targs.is_empty() => {
                let defaults = prog.func(f).params.iter().map(|p| p.default.as_ref()).collect();
                let given = self.given(defaults, args)?;
                let level = self.level;
                let is_sure = self.typed.fails.get(&DeclRef::Fn(f)).is_none_or(|fails| fails.is_empty());
                let steps = if is_sure { 0 } else { self.owes_all() };
                return Some(self.held(e, move |it| {
                    let at = given.places(it)?;
                    it.charge(steps)?;
                    match it.call_code(f, at, level) {
                        // Its steps are not spent.
                        Err(Stop::Fail(_)) if is_sure => Err(Stop::Trouble),
                        gave => gave,
                    }
                }));
            }
            Callee::Word(_) | Callee::OnType(..) => {
                let given = self.given(vec![None; args.len()], args)?;
                let (steps, span) = (self.owes_all(), e.span);
                return Some(self.held(e, move |it| {
                    let at = given.places(it)?;
                    it.charge(steps)?;
                    let args = it.slots.drain(at..).map(Some).collect();
                    ran(match callee {
                        Callee::Word(word) => it.word(word, args, span),
                        Callee::OnType(word, op) => it.on_type(word, op, args, span),
                        _ => return Err(Stop::Trouble),
                    })
                }));
            }
            Callee::Variant(t, _) if t == prog.option_type => self.given(vec![None; args.len()], args)?.together(),
            // Its parts have to come to its size too.
            Callee::Record(t) if prog.layout_of(t).is_some() => return None,
            Callee::Record(t) | Callee::Variant(t, _) => match (&prog.ty(t).def, callee) {
                (TypeDef::Record(fields), Callee::Record(_)) => self.fields(fields, &targs, args)?,
                (TypeDef::Sum(variants), Callee::Variant(_, tag)) => {
                    self.fields(&variants.get(tag as usize)?.fields, &targs, args)?
                }
                _ => return None,
            },
            _ => return None,
        };
        Some(Made::Value(Box::new(move |it| {
            let made = made(it)?;
            match callee {
                Callee::Record(t) => Ok(Value::Record(t, made)),
                Callee::Variant(t, tag) => Ok(Value::Variant(t, tag, made)),
                _ => Err(Stop::Trouble),
            }
        })))
    }

    /// The values that `args` give, `defaults` those of what is left out. Each is evaluated in the order in which it is
    /// written, and what is left out after them.
    fn given(&mut self, defaults: Vec<Option<&'p Expr>>, args: &'p Args) -> Option<Given> {
        let lends = args.iter().flatten().any(|x| matches!(x.kind, ExprKind::Borrow { mutable: true, .. }));
        let is_whole = args.iter().zip(&defaults).all(|(arg, default)| match (arg, default) {
            (Some(_), _) => true,
            // One that looks at an argument before it is left to the tree.
            (None, Some(default)) => self.stands_alone(default),
            (None, None) => false,
        });
        if lends || !is_whole || args.len() != defaults.len() {
            return None;
        }
        let count = args.len();
        let mut ops: Vec<(usize, Op<Value>)> = Vec::with_capacity(count);
        for i in args.written().iter().map(|i| *i as usize) {
            if let Some(x) = args[i].as_ref() {
                ops.push((i, self.get(x)));
            }
        }
        let fails = self.fails();
        for (i, default) in defaults.into_iter().enumerate().filter(|(i, _)| args[*i].is_none()) {
            ops.extend(default.map(|x| (i, self.get(x))));
        }
        let are_written = ops.iter().enumerate().all(|(n, (i, _))| n == *i);
        Some(Given { ops, count, are_written, defaults_fail: self.fails() != fails })
    }

    /// The values of `fields`, each asked whether it is of its type.
    fn fields(&mut self, fields: &'p [Field], targs: &[TyArg], args: &'p Args) -> Option<Op<Rc<[Value]>>> {
        let given = self.given(fields.iter().map(|f| f.default.as_ref()).collect(), args)?;
        // What is asked of the fields before it comes first, and takes steps.
        if given.defaults_fail {
            return None;
        }
        let mut checks = Vec::new();
        for (i, field) in fields.iter().enumerate() {
            let check = self.check(&field.ty.subst(targs), LabelSet::of(&field.labels));
            checks.extend(check.map(|check| (i, check)));
        }
        let level = self.level;
        Some(Box::new(move |it| {
            let at = given.places(it)?;
            for (i, check) in &checks {
                let v = it.slots[at + i].clone();
                check.ask(it, &v, level)?;
            }
            Ok(it.slots.drain(at..).collect())
        }))
    }

    /// Whether `e` names no local that is not its own.
    fn stands_alone(&self, e: &Expr) -> bool {
        let mut names = false;
        visit::walk_expr(self.prog, e, &mut |x| names |= matches!(x.kind, ExprKind::Local(_)));
        !names
    }

    /// `r.with(f: v)`.
    fn with(&mut self, e: &'p Expr, recv: &'p Expr, fields: &'p [(Name, Expr)]) -> Option<Made> {
        let Some(Type::Named(ty, targs)) = self.typed.ty(e) else { return None };
        let TypeDef::Record(declared) = &self.prog.ty(*ty).def else { return None };
        // Its parts have to come to its size too.
        if self.prog.layout_of(*ty).is_some() {
            return None;
        }
        let places: Vec<usize> =
            fields.iter().map(|(name, _)| declared.iter().position(|f| f.name == *name)).collect::<Option<_>>()?;
        let targs = Env::default().found(targs);
        let of = self.get::<Value>(recv);
        let values: Vec<Op<Value>> = fields.iter().map(|(_, x)| self.get(x)).collect();
        let changes: Vec<_> = places
            .into_iter()
            .zip(values)
            .map(|(i, value)| {
                let f = &declared[i];
                (i, value, self.check(&f.ty.subst(&targs), LabelSet::of(&f.labels)))
            })
            .collect();
        let level = self.level;
        Some(Made::Value(Box::new(move |it| {
            let Value::Record(t, mut parts) = of(it)? else { return Err(Stop::Trouble) };
            let at = it.slots.len();
            for (_, value, _) in &changes {
                let v = value(it)?;
                it.slots.push(v);
            }
            for (n, (i, _, check)) in changes.iter().enumerate() {
                let v = std::mem::replace(&mut it.slots[at + n], Value::Unit);
                check.iter().try_for_each(|check| check.ask(it, &v, level))?;
                *Rc::make_mut(&mut parts).get_mut(*i).ok_or(Stop::Trouble)? = v;
            }
            it.slots.truncate(at);
            Ok(Value::Record(t, parts))
        })))
    }
}

/// A link of a comparison that is not of two whole numbers alone.
struct Link {
    op: CmpOp,
    span: spec_lang_syntax::Span,
}

impl Link {
    fn holds(&self, it: &Interp<'_>, a: &Value, b: &Value) -> Ran<bool> {
        match (a, b) {
            (Value::Int(a), Value::Int(b)) if self.op != CmpOp::In => Ok(holds(self.op, a.cmp(b))),
            _ => ran(it.compare_one(self.op, a, b, self.span)),
        }
    }
}

fn is(v: Value) -> Made {
    Made::Value(Box::new(move |_| Ok(v.clone())))
}

fn size(v: &Value) -> Option<i128> {
    match v {
        Value::List(xs) | Value::Array(xs) => Some(xs.len() as i128),
        Value::Set(xs) => Some(xs.len() as i128),
        Value::Map(m) => Some(m.len() as i128),
        _ => None,
    }
}

fn comparable(v: Value) -> Ran<Value> {
    if v.comparable() { Ok(v) } else { Err(Stop::Trouble) }
}

fn parts(it: &mut Interp<'_>, xs: &[Op<Value>]) -> Ran<Rc<[Value]>> {
    let at = it.slots.len();
    for x in xs {
        let v = x(it)?;
        it.slots.push(v);
    }
    Ok(it.slots.drain(at..).collect())
}

/// What `op` gives, or the failure that it ends with. `after` are the steps it owes when it has ended well.
fn caught<T>(it: &mut Interp<'_>, op: &Op<T>, after: u64) -> Ran<Result<T, Rc<Failure>>> {
    let at = it.slots.len();
    match op(it) {
        Ok(v) => {
            it.charge(after)?;
            Ok(Ok(v))
        }
        Err(Stop::Fail(f)) => {
            // The arguments of calls that did not come to be made.
            it.slots.truncate(at);
            it.missed = None;
            Ok(Err(f))
        }
        Err(Stop::Trouble) => Err(Stop::Trouble),
    }
}

/// The arguments of a call, by the places of the parameters and in the order in which they are evaluated.
struct Given {
    ops: Vec<(usize, Op<Value>)>,
    count: usize,
    /// Whether that is the order of the parameters.
    are_written: bool,
    defaults_fail: bool,
}

impl Given {
    /// Evaluates them into the places from the first free one on, which it gives.
    fn places(&self, it: &mut Interp<'_>) -> Ran<usize> {
        let at = it.slots.len();
        if self.are_written {
            for (_, x) in &self.ops {
                let v = x(it)?;
                it.slots.push(v);
            }
            return Ok(at);
        }
        it.slots.resize(at + self.count, Value::Unit);
        for (i, x) in &self.ops {
            let v = x(it)?;
            it.slots[at + i] = v;
        }
        Ok(at)
    }

    /// All of them as they are.
    fn together(self) -> Op<Rc<[Value]>> {
        Box::new(move |it| {
            let at = self.places(it)?;
            Ok(it.slots.drain(at..).collect())
        })
    }
}

/// The expression `e` for who asks of it where it stands and what type it has.
pub(super) fn shell(e: &Expr) -> Expr {
    Expr { id: e.id, kind: ExprKind::Unit, span: e.span }
}

impl Interp<'_> {
    pub(super) fn take_gave(&mut self) -> Value {
        std::mem::replace(&mut self.gave, Value::Unit)
    }
}
