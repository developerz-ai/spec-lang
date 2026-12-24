//! Statements as closures. Each says whether the body has given its value: then that stands in `Interp::gave`.

use super::each::items;
use super::make::{Branch, Held, Made, Maker};
use super::{Op, Ran, Stop, ran};
use crate::eval::{Key, mutated, part_mut, put, within_type};
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_ir::*;
use std::borrow::Cow;

/// A statement, and whether it can give the value of the body and also not.
struct Said {
    run: Op<bool>,
    parts: bool,
}

impl<'p> Maker<'p> {
    pub(super) fn block(&mut self, b: &'p Block) -> Op<bool> {
        self.stmts(b).run
    }

    fn stmts(&mut self, b: &'p Block) -> Said {
        let scope = self.scope();
        let (mut run, mut parts) = (Vec::with_capacity(b.stmts.len()), false);
        for s in &b.stmts {
            let said = self.stmt(s);
            run.push(said.run);
            parts |= said.parts;
            // Nobody comes to what stands behind it.
            if matches!(s.kind, StmtKind::Return(_)) {
                break;
            }
        }
        self.leave(scope);
        let last = run.pop();
        // Whoever gave the value on the way does not come to the steps that are owed for the rest.
        let rest = if parts { self.so_far() } else { 0 };
        let all = move |it: &mut Interp<'_>| {
            for s in &run {
                if s(it)? {
                    return Ok(true);
                }
            }
            let Some(last) = &last else { return Ok(false) };
            let gave = last(it)?;
            it.charge(rest)?;
            Ok(gave)
        };
        Said { run: Box::new(all), parts }
    }

    /// The block of a loop or of one of several ways.
    fn way(&mut self, b: &'p Block) -> (Branch<bool>, bool) {
        let mut returns = false;
        let way = self.apart(|m| {
            let said = m.stmts(b);
            returns = said.parts || b.stmts.iter().any(|s| matches!(s.kind, StmtKind::Return(_)));
            said.run
        });
        (way, returns)
    }

    fn stmt(&mut self, s: &'p Stmt) -> Said {
        let before = self.now();
        self.owes(1);
        if let Some(said) = self.deeper(|m| m.stmt_kind(s)) {
            return said;
        }
        self.back(before);
        let (locals, steps, here, own) = (self.locals(), self.owes_all(), self.level, s.clone());
        let run = Box::new(move |it: &mut Interp<'_>| {
            it.charge(steps)?;
            match it.among(&locals, here, |it, env| it.exec(env, &own))? {
                crate::eval::Flow::Normal => Ok(false),
                crate::eval::Flow::Return(v) => it.gives(v),
            }
        });
        Said { run, parts: true }
    }

    /// `None` of a form that is left to the tree. One that binds a local never is.
    fn stmt_kind(&mut self, s: &'p Stmt) -> Option<Said> {
        let here = self.level;
        let says = |run: Op<bool>| Some(Said { run, parts: false });
        match &s.kind {
            StmtKind::Let { name, ty, value, .. } => {
                let value = self.expr(value);
                let check = ty.as_ref().and_then(|ty| self.check(ty, self.labels.at(s.span)));
                let slot = self.bind(*name);
                let set = into_slot(slot, value);
                says(match check {
                    None => set,
                    Some(check) => Box::new(move |it| {
                        set(it)?;
                        check.ask_slot(it, slot, here)?;
                        Ok(false)
                    }),
                })
            }
            StmtKind::Assign { place, value } if !place.path.is_empty() => {
                let (slot, ty) = self.local(place)?;
                let (key, item) = self.types_at(place, ty)?;
                let v = self.get::<Value>(value);
                let steps_in = self.steps_in(place);
                let (steps, labels, span) = (self.owes_all(), self.labels.at(place.span), place.span);
                let item = item.and_then(|ty| self.check(&ty, labels));
                let key = key.and_then(|ty| self.check(&ty, labels));
                says(Box::new(move |it| {
                    let v = v(it)?;
                    let keys = keys(it, &steps_in)?;
                    it.charge(steps)?;
                    item.iter().try_for_each(|check| check.ask(it, &v, here))?;
                    if let (Some(check), Some(Key::Index(k))) = (&key, keys.last()) {
                        check.ask(it, k, here)?;
                    }
                    let (prog, at) = (it.prog, it.base + slot);
                    ran(put(prog, &mut it.slots[at], &keys, v, span))?;
                    Ok(false)
                }))
            }
            StmtKind::Assign { place, value } => {
                let (slot, ty) = self.local(place)?;
                let value = self.expr(value);
                let check = ty.and_then(|ty| self.check(ty, self.labels.at(place.span)));
                let Some(check) = check else { return says(into_slot(slot, value)) };
                let value = Value::op(value);
                says(Box::new(move |it| {
                    let v = value(it)?;
                    check.ask(it, &v, here)?;
                    it.set(slot, v);
                    Ok(false)
                }))
            }
            StmtKind::Mutate { place, op, args } => {
                let (slot, ty) = self.local(place)?;
                let (key, value) = self.types_at(place, ty)?;
                if [key, value].iter().flatten().any(|ty| is_refined(self.prog, ty)) {
                    return None;
                }
                let args = self.all(args);
                let steps_in = self.steps_in(place);
                let (steps, op, span, at_place) = (self.owes_all(), *op, s.span, place.span);
                says(Box::new(move |it| {
                    let args = args.iter().map(|x| x(it)).collect::<Ran<Vec<_>>>()?;
                    let keys = keys(it, &steps_in)?;
                    it.charge(steps)?;
                    if let (MutOp::Insert, [x]) = (op, args.as_slice())
                        && !x.comparable()
                    {
                        return Err(Stop::Trouble);
                    }
                    let (prog, at) = (it.prog, it.base + slot);
                    ran(part_mut(prog, &mut it.slots[at], &keys, at_place)
                        .and_then(|v| mutated(prog, v, op, args, span)))?;
                    Ok(false)
                }))
            }
            StmtKind::Expr(e) => says(match self.expr(e) {
                Made::Int(n) => dropped(n.op()),
                Made::Bool(b) => dropped(b),
                Made::Value(v) => dropped(v),
            }),
            StmtKind::Return(value) => {
                let value = match value {
                    Some(e) => self.get::<Value>(e),
                    None => Box::new(|_: &mut Interp<'_>| Ok(Value::Unit)),
                };
                says(Box::new(move |it| {
                    let v = value(it)?;
                    it.gives(v)
                }))
            }
            StmtKind::If { cond, then, els } => {
                let scope = self.scope();
                let cond = self.get::<bool>(cond);
                let before = self.so_far();
                let ((mut then, a), els) = (self.way(then), els.as_ref().map(|b| self.way(b)));
                self.leave(scope);
                then.start += before;
                let (els, b) = match els {
                    Some((mut els, b)) => {
                        els.start += before;
                        (Ok(els), b)
                    }
                    None => (Err(before), false),
                };
                let run = Box::new(move |it: &mut Interp<'_>| match (cond(it)?, &els) {
                    (true, _) => then.run(it),
                    (false, Ok(els)) => els.run(it),
                    (false, Err(steps)) => {
                        it.charge(*steps)?;
                        Ok(false)
                    }
                });
                Some(Said { run, parts: a || b })
            }
            StmtKind::Match { scrutinee, arms } if arms.iter().all(|arm| self.has_patterns(&arm.pattern)) => {
                let v = self.get::<Value>(scrutinee);
                let before = self.so_far();
                let mut parts = false;
                let arms: Vec<_> = arms
                    .iter()
                    .map(|arm| {
                        let scope = self.scope();
                        let pattern = self.pattern(&arm.pattern);
                        let (body, returns) = self.way(&arm.body);
                        parts |= returns;
                        self.leave(scope);
                        (pattern, body)
                    })
                    .collect();
                let run = Box::new(move |it: &mut Interp<'_>| {
                    let v = v(it)?;
                    it.charge(before)?;
                    for (pattern, body) in &arms {
                        if pattern(it, &v)? {
                            return body.run(it);
                        }
                    }
                    Err(Stop::Trouble)
                });
                Some(Said { run, parts })
            }
            StmtKind::For { var, iter, body } => {
                let of = self.get::<Value>(iter);
                let before = self.so_far();
                let scope = self.scope();
                let slot = self.bind(*var);
                let (body, parts) = self.way(body);
                self.leave(scope);
                let run = Box::new(move |it: &mut Interp<'_>| {
                    let of = of(it)?;
                    it.charge(before)?;
                    if matches!(of, Value::Map(_)) {
                        return Err(Stop::Trouble);
                    }
                    let mut gave = false;
                    items(it, &of, &mut |it, x| {
                        it.set(slot, x);
                        gave = body.run(it)?;
                        Ok(!gave)
                    })?;
                    Ok(gave)
                });
                Some(Said { run, parts })
            }
            StmtKind::While { cond, body } => {
                let before = self.so_far();
                let scope = self.scope();
                let cond = self.apart(|m| m.get::<bool>(cond));
                let (body, parts) = self.way(body);
                self.leave(scope);
                let run = Box::new(move |it: &mut Interp<'_>| {
                    it.charge(before)?;
                    while cond.run(it)? {
                        if body.run(it)? {
                            return Ok(true);
                        }
                    }
                    Ok(false)
                });
                Some(Said { run, parts })
            }
            StmtKind::Match { .. } | StmtKind::MemberCall { .. } | StmtKind::Assert(_) | StmtKind::Expect { .. } => {
                None
            }
        }
    }

    /// The local that a place is in, and the type that its `var` has.
    fn local(&self, place: &'p Place) -> Option<(usize, Option<&'p Ty>)> {
        match &place.root {
            PlaceRoot::Local { name, ty } => Some((self.place(*name)?, ty.as_ref())),
            _ => None,
        }
    }

    /// The types that a write at `place`, in a local of the type `ty`, keeps: that of the last key, and that of what is
    /// there. `None` where a claim of what is around it has to hold too, or where only the value tells the types.
    fn types_at(&self, place: &'p Place, ty: Option<&'p Ty>) -> Option<TypesAt<'p>> {
        let (mut key, mut item) = (None, ty.map(Cow::Borrowed));
        for step in &place.path {
            let field = if let PlaceStep::Field(f) = step { Some(*f) } else { None };
            let Some(around) = item else {
                if field.is_some() {
                    return None;
                }
                continue;
            };
            let (around, claims) = open(self.prog, around);
            if !claims.is_empty() {
                return None;
            }
            (key, item) = within_type(self.prog, &around, field);
        }
        Some((key, item))
    }

    fn steps_in(&mut self, place: &'p Place) -> Vec<StepIn> {
        let step = |step: &'p PlaceStep| match step {
            PlaceStep::Field(f) => StepIn::Field(*f),
            PlaceStep::Index(k) => StepIn::Index(self.get(k)),
        };
        place.path.iter().map(step).collect()
    }
}

type TypesAt<'p> = (Option<Cow<'p, Ty>>, Option<Cow<'p, Ty>>);

/// A step into a place, whose key is still to be evaluated.
enum StepIn {
    Field(Name),
    Index(Op<Value>),
}

fn keys(it: &mut Interp<'_>, steps: &[StepIn]) -> Ran<Vec<Key>> {
    let key = |step: &StepIn| match step {
        StepIn::Field(f) => Ok(Key::Field(*f)),
        StepIn::Index(k) => Ok(Key::Index(k(it)?)),
    };
    steps.iter().map(key).collect()
}

fn dropped<T: 'static>(op: Op<T>) -> Op<bool> {
    Box::new(move |it| op(it).map(|_| false))
}

fn into_slot(slot: usize, value: Made) -> Op<bool> {
    match value {
        Made::Int(n) => {
            let n = n.op();
            Box::new(move |it| {
                let n = n(it)?;
                it.set(slot, Value::Int(n));
                Ok(false)
            })
        }
        other => {
            let v = Value::op(other);
            Box::new(move |it| {
                let v = v(it)?;
                it.set(slot, v);
                Ok(false)
            })
        }
    }
}

impl Interp<'_> {
    /// `v` is the value of the body, or of the block, that runs.
    fn gives(&mut self, v: Value) -> Ran<bool> {
        self.gave = v;
        Ok(true)
    }
}
