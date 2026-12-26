//! Statements, places and test steps.

use super::machine::{Env, Flow, Halt, Halted, Machine, TRUSTED, mismatch, runtime};
use super::prims::item;
use super::show::{exact, said, show};
use super::value::{Failure, Value};
use crate::node::*;
use spec_lang_diag::{Diag, Severity};
use spec_lang_ir::LabelSet;
use spec_lang_syntax::Span;
use std::rc::Rc;

/// One step into a place, its key evaluated.
#[derive(PartialEq, Eq)]
pub(crate) enum Key<'l> {
    Field(u32),
    Map(Value<'l>),
    List(Value<'l>),
    /// Outside is no failure.
    Array(Value<'l>),
}

impl<'l> Machine<'l> {
    pub(crate) fn exec_block(&mut self, env: &mut Env<'l>, b: &'l Block) -> Halted<'l, Flow<'l>> {
        let mark = env.mark();
        let r = self.exec_stmts(env, &b.stmts);
        env.truncate(mark);
        r
    }

    fn exec_stmts(&mut self, env: &mut Env<'l>, stmts: &'l [Stmt]) -> Halted<'l, Flow<'l>> {
        for s in stmts {
            if let Flow::Return(v) = self.exec(env, s)? {
                return Ok(Flow::Return(v));
            }
        }
        Ok(Flow::Normal)
    }

    pub fn exec(&mut self, env: &mut Env<'l>, s: &'l Stmt) -> Halted<'l, Flow<'l>> {
        self.tick(s.span)?;
        let flow =
            self.nest(Some(s.span), |m| m.exec_kind(env, s)).inspect_err(|halt| self.ends_at(s.span, halt, false))?;
        self.got_past(s.span);
        Ok(flow)
    }

    fn exec_kind(&mut self, env: &mut Env<'l>, s: &'l Stmt) -> Halted<'l, Flow<'l>> {
        #[cfg(test)]
        self.asks_owner(env, s)?;
        match &s.kind {
            StmtKind::Let { name, check, value, .. } => {
                let v = self.eval(env, value)?;
                if let Some(ty) = check
                    && let Some(reason) = self.conform(&v, ty, self.lir.labels.at(s.span))?
                {
                    return Err(Diag::error("E-CLAIM", s.span, format!("`{name}`: {reason}")).into());
                }
                #[cfg(test)]
                let v =
                    if self.grown.as_ref().and_then(|g| g.owner(s)).is_some_and(|o| o.copies) { v.copied() } else { v };
                env.push(name, v);
            }
            StmtKind::Assign { place, value } => {
                let v = self.eval(env, value)?;
                let keys = self.keys(env, place)?;
                self.write(env, place, &keys, v, s.span)?;
            }
            StmtKind::Mutate { place, op, args, was } => {
                let mut vals = self.eval_all(env, args)?;
                let keys = self.keys(env, place)?;
                let cur = read(self.root(env, place, s.span)?, &keys, s.span)?;
                let before = was.as_ref().map(|x| (&x.name, cur.clone()));
                vals.insert(0, cur);
                let new = self.computed(*op, vals, &place.ty, s.span)?;
                self.write(env, place, &keys, new, s.span)?;
                if let Some((name, before)) = before {
                    env.push(name, before);
                }
            }
            StmtKind::Expr(e) => {
                self.eval(env, e)?;
            }
            StmtKind::Return(v) => {
                let v = match v {
                    Some(e) => self.eval(env, e)?,
                    None => Value::Unit,
                };
                return Ok(Flow::Return(v));
            }
            StmtKind::Assert(e) => {
                self.notes.premise(e.span, true);
                let mut seen = Vec::new();
                if !self.judge(env, e, false, &mut seen)? {
                    let lir = self.lir;
                    let d = Diag::assert_failed(
                        e.span,
                        seen,
                        |at| lir.sources.slice(at),
                        |(at, v)| said(lir, lir.labels.at(*at), v),
                    );
                    return Err(Halt::Check(Box::new(d)));
                }
            }
            StmtKind::For { var, iter, body, .. } => {
                let Value::List(items) = self.eval(env, iter)? else {
                    return Err(runtime(iter.span, "`for` over a value that is not a List"));
                };
                for x in items.iter() {
                    let mark = env.mark();
                    env.push(var, x.clone());
                    let r = self.exec_block(env, body);
                    env.truncate(mark);
                    if let Flow::Return(v) = r? {
                        return Ok(Flow::Return(v));
                    }
                }
            }
            StmtKind::While { cond, body } => {
                while self.truth(env, cond)? {
                    if let Flow::Return(v) = self.exec_block(env, body)? {
                        return Ok(Flow::Return(v));
                    }
                }
            }
            StmtKind::If { cond, then, els } => {
                let flow = if self.truth(env, cond)? {
                    self.exec_block(env, then)?
                } else {
                    match els {
                        Some(b) => self.exec_block(env, b)?,
                        None => Flow::Normal,
                    }
                };
                if let Flow::Return(v) = flow {
                    return Ok(Flow::Return(v));
                }
            }
            StmtKind::Match { scrutinee, arms } => {
                let v = self.eval(env, scrutinee)?;
                for arm in arms {
                    let mark = env.mark();
                    if self.matches(env, &v, &arm.pat)? {
                        let flow = self.exec_block(env, &arm.body);
                        env.truncate(mark);
                        return flow;
                    }
                    env.truncate(mark);
                }
                return Err(runtime(
                    s.span,
                    format!("no arm matches {}", said(self.lir, self.lir.labels.at(scrutinee.span), &v)),
                ));
            }
            StmtKind::Expect { subject, expect } => {
                self.notes.premise(subject.span, true);
                self.expect(env, subject, expect, s.span)?;
            }
        }
        Ok(Flow::Normal)
    }

    /// `subject -> value;` or `subject -> fail E;`.
    fn expect(&mut self, env: &mut Env<'l>, subject: &'l Expr, expect: &'l Expected, span: Span) -> Halted<'l, ()> {
        let lir = self.lir;
        let whole = |r: &Result<Value<'l>, Rc<Failure<'l>>>| match r {
            Ok(v) => exact(lir, v),
            Err(f) => exact(lir, &Value::Failure(f.clone())),
        };
        let wants = if let Expected::Value(e) = expect { lir.labels.at(e.span) } else { LabelSet::NONE };
        let gives = lir.labels.at(subject.span);
        let text = |labels: LabelSet, r: &Result<Value<'l>, Rc<Failure<'l>>>| match r {
            Ok(v) => said(lir, labels, v),
            Err(f) => show(lir, &Value::Failure(f.clone())),
        };
        let got = match self.eval(env, subject) {
            Ok(v) => Ok(v),
            Err(Halt::Fail(f)) => Err(f),
            Err(h) => return Err(h),
        };
        if let Some(record) = &mut self.record {
            record.line(&whole(&got));
        }
        let wanted = match expect {
            Expected::Value(e) => Ok(self.eval(env, e)?),
            Expected::Fail { name, args } => {
                Err(Rc::new(Failure { name: name.clone(), data: self.eval_all(env, args)? }))
            }
        };
        let ok = match (&got, &wanted) {
            (Ok(a), Ok(b)) => a == b,
            (Err(a), Err(b)) => a.name == b.name && (b.data.is_empty() || a.data == b.data),
            _ => false,
        };
        if ok {
            return Ok(());
        }
        let (w, g) = (text(wants, &wanted), text(gives, &got));
        Err(Halt::Check(Box::new(
            Diag::new(Severity::Failure, "F-TEST", format!("the step gave {g}")).with_span(span).with_sides(w, g),
        )))
    }

    pub(crate) fn keys(&mut self, env: &mut Env<'l>, p: &'l Place) -> Halted<'l, Vec<Key<'l>>> {
        let mut out = Vec::with_capacity(p.path.len());
        for step in &p.path {
            out.push(match step {
                PlaceStep::Field { index, .. } => Key::Field(*index),
                PlaceStep::MapKey(k) => Key::Map(self.eval(env, k)?),
                PlaceStep::ListIndex(k) => Key::List(self.eval(env, k)?),
                PlaceStep::ArrayIndex(k) => Key::Array(self.eval(env, k)?),
            });
        }
        Ok(out)
    }

    fn root(&self, env: &Env<'l>, p: &Place, span: Span) -> Halted<'l, Value<'l>> {
        match &p.root {
            PlaceRoot::State(s) => self.state(*s, span),
            PlaceRoot::Local(n) => env.get(n).cloned().ok_or_else(|| runtime(span, format!("`{n}` has no value"))),
        }
    }

    fn broken(&self, p: &Place, reason: &str, span: Span) -> Halt<'l> {
        let name = match &p.root {
            PlaceRoot::State(s) => &self.lir.state(*s).info.qualified,
            PlaceRoot::Local(n) => n,
        };
        Diag::error("E-CLAIM", span, format!("a write to {name} breaks its type: {reason}")).into()
    }

    /// `@given(seats[1] -> v)`: the place holds it from here on, whatever a flow says of the move.
    pub(super) fn give(&mut self, p: &'l Place, value: &'l Expr) -> Halted<'l, ()> {
        let mut env = Env::default();
        let v = self.eval(&mut env, value)?;
        let keys = self.keys(&mut env, p)?;
        self.write(&mut env, p, &keys, v, value.span)?;
        if let PlaceRoot::State(s) = p.root { self.placed(s) } else { Ok(()) }
    }

    /// Write `v` at a place: the value and the key meet their declared types,
    /// and the value made holds the claims around the place; then it is stored.
    fn write(&mut self, env: &mut Env<'l>, p: &'l Place, keys: &[Key<'l>], v: Value<'l>, span: Span) -> Halted<'l, ()> {
        let labels = self.lir.labels.at(span);
        if let Some(ty) = &p.check
            && let Some(reason) = self.conform(&v, ty, labels)?
        {
            let reason = if p.trusted { format!("{TRUSTED}: {reason}") } else { reason };
            return Err(self.broken(p, &reason, span));
        }
        if let (Some(ty), Some(Key::Map(k))) = (&p.key, keys.last())
            && let Some(reason) = self.conform(k, ty, labels)?
        {
            return Err(self.broken(p, &format!("the key: {reason}"), span));
        }
        // A write to the whole of it does not read what it was.
        let new = if keys.is_empty() { v } else { update(self.root(env, p, span)?, keys, v, span)? };
        for (depth, claim) in &p.around {
            let part = read(new.clone(), &keys[..*depth as usize], span)?;
            if let Some(reason) = self.claim(&part, *claim, labels)? {
                return Err(self.broken(p, &reason, span));
            }
        }
        match &p.root {
            PlaceRoot::State(s) => self.world[s.index()] = new,
            PlaceRoot::Local(n) => {
                env.set(n, new);
            }
        }
        Ok(())
    }
}

/// The part of `v` the keys lead to.
fn read<'l>(mut v: Value<'l>, keys: &[Key<'l>], span: Span) -> Halted<'l, Value<'l>> {
    for k in keys {
        v = match (k, &v) {
            (Key::Field(i), Value::Record(_, fs)) => {
                fs.get(*i as usize).cloned().ok_or_else(|| runtime(span, "no such field"))?
            }
            (Key::Map(k), Value::Map(m)) => m.get(k).cloned().ok_or_else(Halt::missing)?,
            (Key::List(Value::Int(i)), Value::List(xs)) => {
                usize::try_from(*i).ok().and_then(|i| xs.get(i)).cloned().ok_or_else(Halt::missing)?
            }
            (Key::Array(Value::Int(i)), Value::List(xs)) => item(xs, *i, span)?.1.clone(),
            _ => return Err(runtime(span, "cannot read inside this value")),
        };
    }
    Ok(v)
}

fn update<'l>(cur: Value<'l>, keys: &[Key<'l>], v: Value<'l>, span: Span) -> Halted<'l, Value<'l>> {
    let Some((k, rest)) = keys.split_first() else { return Ok(v) };
    match (cur, k) {
        (Value::Map(mut m), Key::Map(key)) => {
            let inner = if rest.is_empty() {
                v
            } else {
                let old = m.get(key).cloned().ok_or_else(Halt::missing)?;
                update(old, rest, v, span)?
            };
            m.insert(key.clone(), inner);
            Ok(Value::Map(m))
        }
        (Value::List(mut xs), Key::List(Value::Int(i))) => {
            let i = usize::try_from(*i).ok().filter(|i| *i < xs.len()).ok_or_else(Halt::missing)?;
            let inner = update(xs[i].clone(), rest, v, span)?;
            Rc::make_mut(&mut xs)[i] = inner;
            Ok(Value::List(xs))
        }
        (Value::List(mut xs), Key::Array(Value::Int(i))) => {
            let (i, old) = item(&xs, *i, span)?;
            let inner = update(old.clone(), rest, v, span)?;
            Rc::make_mut(&mut xs)[i] = inner;
            Ok(Value::List(xs))
        }
        (Value::Record(t, mut fs), Key::Field(i)) => {
            let i = *i as usize;
            if i >= fs.len() {
                return Err(runtime(span, "no such field"));
            }
            let inner = update(fs[i].clone(), rest, v, span)?;
            Rc::make_mut(&mut fs)[i] = inner;
            Ok(Value::Record(t, fs))
        }
        _ => Err(mismatch(span, "cannot write inside this value")),
    }
}

#[cfg(test)]
impl<'l> Machine<'l> {
    /// Stops at a change of a collection that is said to be the local's own while somebody else holds it.
    fn asks_owner(&self, env: &Env<'l>, s: &Stmt) -> Halted<'l, ()> {
        let (StmtKind::Assign { place, .. } | StmtKind::Mutate { place, .. }) = &s.kind else { return Ok(()) };
        let PlaceRoot::Local(n) = &place.root else { return Ok(()) };
        let holders = match env.get(n) {
            Some(Value::List(x)) => Rc::strong_count(x),
            Some(Value::Set(x)) => Rc::strong_count(x),
            Some(Value::Map(x)) => x.holders(),
            _ => 1,
        };
        if holders > 1 && self.grown.as_ref().is_some_and(|g| g.is_own_change(s)) {
            return Err(runtime(s.span, format!("`{n}` is not alone with what it holds")));
        }
        Ok(())
    }
}

#[cfg(test)]
impl Value<'_> {
    /// The same collection, held by nobody yet.
    fn copied(&self) -> Self {
        match self {
            Value::List(x) => Value::List(Rc::new((**x).clone())),
            Value::Set(x) => Value::Set(Rc::new((**x).clone())),
            Value::Map(x) => Value::Map(x.iter().map(|(k, v)| (k.clone(), v.clone())).collect()),
            _ => self.clone(),
        }
    }
}
