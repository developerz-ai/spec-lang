//! Methods as closures. One that asks a function of item after item runs what is written there among the locals that are
//! there, as [`crate::stdlib::each`] does.

use super::make::{Held, Made, Maker};
use super::number::Num;
use super::{Op, Ran, Stop, ran};
use crate::error::Halt;
use crate::interp::Interp;
use crate::stdlib::{Seq, Way, writes_locals};
use crate::value::Value;
use spec_lang_ir::{Arg, Expr, ExprKind, Lambda, LambdaBody, Name};
use spec_lang_types::Type;
use std::collections::BTreeSet;
use std::rc::Rc;

/// More numbers than this in a range nobody goes through.
const MOST: i128 = 10_000_000;

/// Gives `take` one item of `of` after another, until it says that it needs no more.
pub(super) fn items(
    it: &mut Interp<'_>,
    of: &Value,
    take: &mut dyn FnMut(&mut Interp<'_>, Value) -> Ran<bool>,
) -> Ran<()> {
    match of {
        Value::List(xs) | Value::Array(xs) => {
            for x in xs.iter() {
                if !take(it, x.clone())? {
                    break;
                }
            }
        }
        Value::Set(xs) => {
            for x in xs.iter() {
                if !take(it, x.clone())? {
                    break;
                }
            }
        }
        Value::Map(m) => {
            for x in m.values() {
                if !take(it, x.clone())? {
                    break;
                }
            }
        }
        Value::Range(r) => {
            let (Value::Int(lo), Value::Int(hi)) = (&r.lo, &r.hi) else { return Err(Stop::Trouble) };
            let end = if r.inclusive { *hi } else { hi.checked_sub(1).ok_or(Stop::Trouble)? };
            if end.saturating_sub(*lo) > MOST {
                return Err(Stop::Trouble);
            }
            for n in *lo..=end {
                if !take(it, Value::Int(n))? {
                    break;
                }
            }
        }
        _ => return Err(Stop::Trouble),
    }
    Ok(())
}

fn halt(stop: Stop) -> Halt {
    match stop {
        Stop::Fail(f) => Halt::Fail(f),
        Stop::Trouble => Halt::Unknown,
    }
}

impl<'p> Maker<'p> {
    pub(super) fn method(&mut self, e: &'p Expr, recv: &'p Expr, name: Name, args: &'p [Arg]) -> Option<Made> {
        let on = self.typed.ty(recv)?;
        if matches!(on, Type::World(_) | Type::Trace(_)) {
            return None;
        }
        let given: Vec<&'p Expr> = args.iter().filter(|a| a.name.is_none()).map(|a| &a.value).collect();
        let is_plain = given.len() == args.len();
        if is_plain && self.is_int(recv) && given.iter().all(|x| self.is_int(x)) {
            match (&*name, given.as_slice()) {
                ("abs", []) => {
                    let n = self.whole(recv).op();
                    return Some(Made::Int(Num::Op(Box::new(move |it| n(it)?.checked_abs().ok_or(Stop::Trouble)))));
                }
                ("min", [x]) => {
                    let (n, x) = (self.whole(recv), self.whole(x));
                    return Some(Made::Int(Num::Op(n.with(x, |n, x| Ok(n.min(x))))));
                }
                ("max", [x]) => {
                    let (n, x) = (self.whole(recv), self.whole(x));
                    return Some(Made::Int(Num::Op(n.with(x, |n, x| Ok(n.max(x))))));
                }
                _ => {}
            }
        }
        if is_plain && let Some(made) = self.asks_each(e, recv, &name, &given) {
            return Some(made);
        }
        let of = self.get::<Value>(recv);
        if let ("get" | "contains", [x]) = (&*name, given.as_slice())
            && is_plain
            && matches!(on, Type::List(_) | Type::Map(..) | Type::Set(_))
        {
            let (x, is_get) = (self.get::<Value>(x), &*name == "get");
            return Some(self.held(e, move |it| {
                let (of, x) = (of(it)?, x(it)?);
                match (&of, &x) {
                    (Value::List(xs), Value::Int(i)) if is_get => {
                        Ok(it.option(usize::try_from(*i).ok().and_then(|i| xs.get(i)).cloned()))
                    }
                    (Value::Map(m), _) if is_get => Ok(it.option(m.get(&x).cloned())),
                    (Value::List(xs), _) if !is_get => Ok(Value::Bool(xs.contains(&x))),
                    (Value::Set(xs), _) if !is_get => Ok(Value::Bool(xs.contains(&x))),
                    _ => Err(Stop::Trouble),
                }
            }));
        }
        let args: Vec<(Option<String>, Op<Value>)> =
            args.iter().map(|a| (a.name.clone(), self.get(&a.value))).collect();
        let (steps, level, call) = (self.owes_all(), self.level, shell(e));
        Some(self.held(e, move |it| {
            let of = of(it)?;
            let args = args.iter().map(|(name, x)| Ok((name.as_deref(), x(it)?))).collect::<Ran<Vec<_>>>()?;
            it.charge(steps)?;
            it.aloud(level, |it| it.method(of, &name, args, &call))
        }))
    }

    /// The function that is written at `e`, if it takes so many arguments and leaves the locals around it as they are.
    fn written(&self, e: &Expr, params: usize) -> Option<&'p Lambda> {
        let ExprKind::Lambda(id) = e.kind else { return None };
        let lambda = self.prog.lambda(id);
        (lambda.params.len() == params && !writes_locals(self.prog, &lambda.body)).then_some(lambda)
    }

    fn body<T: Held + 'static>(&mut self, lambda: &'p Lambda) -> Op<T> {
        match &lambda.body {
            LambdaBody::Expr(e) => self.get(e),
            LambdaBody::Block(b) => {
                let run = self.block(b);
                Box::new(move |it| T::of(if run(it)? { it.take_gave() } else { Value::Unit }))
            }
        }
    }

    fn asks_each(&mut self, e: &'p Expr, recv: &'p Expr, name: &str, args: &[&'p Expr]) -> Option<Made> {
        let on = self.typed.ty(recv)?;
        let kind = match on {
            Type::List(_) | Type::Array(..) => Seq::List,
            Type::Set(_) => Seq::Set,
            Type::RangeOf(of) if matches!(&**of, Type::Int(unit) if unit.is_none()) => Seq::Range,
            Type::Map(..) if name == "filter" => Seq::List,
            _ => return None,
        };
        if let ("fold", [start, f]) = (name, args) {
            let f = self.written(f, 2)?;
            let &[sum, x] = &f.params[..] else { return None };
            let (of, start) = (self.get::<Value>(recv), self.get::<Value>(start));
            self.owes(1);
            self.needs(1);
            let before = self.so_far();
            let scope = self.scope();
            let (sum, x) = (self.bind(sum), self.bind(x));
            let body = self.apart(|m| m.body::<Value>(f));
            self.leave(scope);
            return Some(self.held(e, move |it| {
                let of = of(it)?;
                let mut so_far = start(it)?;
                it.charge(before)?;
                items(it, &of, &mut |it, item| {
                    it.set(sum, std::mem::replace(&mut so_far, Value::Unit));
                    it.set(x, item);
                    so_far = body.run(it)?;
                    Ok(true)
                })?;
                Ok(so_far)
            }));
        }
        let (way, &[f]) = (Way::of(name)?, args) else { return None };
        let f = self.written(f, 1)?;
        let of = self.get::<Value>(recv);
        // That of making a function of it.
        self.owes(1);
        self.needs(1);
        let is_int = self.is_int(e);
        let is_simple = matches!(way, Way::All | Way::Any | Way::Filter | Way::Map) || way == Way::Sum && is_int;
        let before = if is_simple { self.so_far() } else { self.owes_all() };
        let scope = self.scope();
        let slot = self.bind(f.params[0]);
        let made = match way {
            Way::All | Way::Any => {
                let (body, wants) = (self.apart(|m| m.body::<bool>(f)), way == Way::Any);
                Made::Bool(Box::new(move |it| {
                    let of = of(it)?;
                    it.charge(before)?;
                    let mut found = false;
                    items(it, &of, &mut |it, x| {
                        it.set(slot, x);
                        found = body.run(it)? == wants;
                        Ok(!found)
                    })?;
                    Ok(found == wants)
                }))
            }
            Way::Filter => {
                let body = self.apart(|m| m.body::<bool>(f));
                Made::Value(Box::new(move |it| {
                    let of = of(it)?;
                    it.charge(before)?;
                    let mut kept = Vec::new();
                    items(it, &of, &mut |it, x| {
                        it.set(slot, x.clone());
                        if body.run(it)? {
                            kept.push(x);
                        }
                        Ok(true)
                    })?;
                    Ok(rebuilt(kind, kept))
                }))
            }
            Way::Map => {
                let body = self.apart(|m| m.body::<Value>(f));
                Made::Value(Box::new(move |it| {
                    let of = of(it)?;
                    it.charge(before)?;
                    let mut made = Vec::new();
                    items(it, &of, &mut |it, x| {
                        it.set(slot, x);
                        made.push(body.run(it)?);
                        Ok(true)
                    })?;
                    Ok(rebuilt(kind, made))
                }))
            }
            Way::Sum if is_int => {
                let body = self.apart(|m| m.body::<i128>(f));
                Made::Int(Num::Op(Box::new(move |it| {
                    let of = of(it)?;
                    it.charge(before)?;
                    let mut sum = 0i128;
                    items(it, &of, &mut |it, x| {
                        it.set(slot, x);
                        sum = sum.checked_add(body.run(it)?).ok_or(Stop::Trouble)?;
                        Ok(true)
                    })?;
                    Ok(sum)
                })))
            }
            _ => {
                let (body, call) = (self.apart(|m| m.body::<Value>(f)), shell(e));
                self.held(e, move |it| {
                    let of = of(it)?;
                    it.charge(before)?;
                    let mut all = Vec::new();
                    items(it, &of, &mut |_, x| {
                        all.push(x);
                        Ok(true)
                    })?;
                    let ask = &mut |it: &mut Interp<'_>, x| {
                        it.set(slot, x);
                        body.run(it).map_err(halt)
                    };
                    ran(it.of_each(kind, all.into_iter(), way, &call, ask))
                })
            }
        };
        self.leave(scope);
        Some(made)
    }
}

/// The call `e` for who asks of it where it stands and what type it has.
fn shell(e: &Expr) -> Expr {
    Expr { id: e.id, kind: ExprKind::Unit, span: e.span }
}

/// What a method gives of a collection of this kind.
fn rebuilt(kind: Seq, items: Vec<Value>) -> Value {
    match kind {
        Seq::Set => Value::Set(Rc::new(items.into_iter().collect::<BTreeSet<_>>())),
        Seq::List | Seq::Range => Value::list(items),
    }
}
