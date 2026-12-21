//! Statements, places, and test steps.

use super::{Env, runtime};
use crate::display::{show, show_ty};
use crate::error::{Halt, Halted};
use crate::interp::Interp;
use crate::value::{Failure, Value};
use spec_lang_diag::Diag;
use spec_lang_ir::*;
use std::rc::Rc;

/// How a statement or block ended.
#[derive(Debug)]
pub enum Flow {
    Normal,
    Return(Value),
}

impl<'p> Interp<'p> {
    pub(crate) fn exec_block(&mut self, env: &mut Env, b: &Block) -> Halted<Flow> {
        let mark = env.mark();
        let r = self.exec_stmts(env, &b.stmts);
        env.truncate(mark);
        r
    }

    fn exec_stmts(&mut self, env: &mut Env, stmts: &[Stmt]) -> Halted<Flow> {
        for s in stmts {
            if let Flow::Return(v) = self.exec(env, s)? {
                return Ok(Flow::Return(v));
            }
        }
        Ok(Flow::Normal)
    }

    /// Run one statement: tests run their bodies a statement at a time, so a
    /// failure names the step.
    pub fn exec(&mut self, env: &mut Env, s: &Stmt) -> Halted<Flow> {
        self.tick(s.span)?;
        self.nest(Some(s.span), |it| it.exec_kind(env, s))
    }

    fn exec_kind(&mut self, env: &mut Env, s: &Stmt) -> Halted<Flow> {
        match &s.kind {
            StmtKind::Let { name, ty, value, .. } => {
                let v = self.eval(env, value)?;
                if let Some(ty) = ty
                    && let Some(reason) = self.conform(&v, ty)?
                {
                    return Err(Diag::error(
                        "E-CLAIM",
                        s.span,
                        format!("`{name}` is not a {}: {reason}", show_ty(self.prog, ty)),
                    )
                    .into());
                }
                env.push(name, v);
            }
            StmtKind::Assign { place, value } => {
                let v = self.eval(env, value)?;
                let keys = self.keys(env, place)?;
                self.assign(env, place, &keys, v)?;
            }
            StmtKind::Mutate { place, op, args } => {
                let args = self.eval_all(env, args)?;
                let keys = self.keys(env, place)?;
                let cur = self.root(env, place)?;
                let cur = self.read(cur, &keys, place.span)?;
                let new = self.mutated(cur, *op, args, s.span)?;
                self.assign(env, place, &keys, new)?;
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
            StmtKind::Assert(e) => match self.eval(env, e)? {
                Value::Bool(true) => {}
                Value::Bool(false) => return Err(self.assert_failed(env, e)),
                v => return Err(self.not_bool(&v, e.span)),
            },
            StmtKind::For { var, iter, body } => {
                let it = self.eval(env, iter)?;
                let items = self.items(it, iter.span)?;
                for x in items {
                    let mark = env.mark();
                    env.push(var, x);
                    let r = self.exec_block(env, body);
                    env.truncate(mark);
                    if let Flow::Return(v) = r? {
                        return Ok(Flow::Return(v));
                    }
                }
            }
            StmtKind::While { cond, body } => loop {
                match self.eval(env, cond)? {
                    Value::Bool(true) => {}
                    Value::Bool(false) => break,
                    v => return Err(self.not_bool(&v, cond.span)),
                }
                if let Flow::Return(v) = self.exec_block(env, body)? {
                    return Ok(Flow::Return(v));
                }
            },
            StmtKind::If { cond, then, els } => {
                let flow = match self.eval(env, cond)? {
                    Value::Bool(true) => self.exec_block(env, then)?,
                    Value::Bool(false) => match els {
                        Some(b) => self.exec_block(env, b)?,
                        None => Flow::Normal,
                    },
                    v => return Err(self.not_bool(&v, cond.span)),
                };
                if let Flow::Return(v) = flow {
                    return Ok(Flow::Return(v));
                }
            }
            StmtKind::Expect { subject, expect } => self.expect(env, subject, expect, s.span)?,
        }
        Ok(Flow::Normal)
    }

    /// The elements a `for` visits, computed once before the loop.
    pub(crate) fn items(&self, v: Value, span: spec_lang_syntax::Span) -> Halted<Vec<Value>> {
        match v {
            Value::List(xs) => Ok((*xs).clone()),
            Value::Set(xs) => Ok(xs.iter().cloned().collect()),
            Value::Range(lo, hi, incl) => {
                let end = if incl { hi } else { hi - 1 };
                if end.saturating_sub(lo) > 10_000_000 {
                    return Err(runtime(span, "a range of more than ten million numbers"));
                }
                Ok((lo..=end).map(Value::Int).collect())
            }
            other => Err(Diag::error(
                "E-TYPE-MISMATCH",
                span,
                format!("`for` needs a List, Set or range, found {}", show(self.prog, &other)),
            )
            .into()),
        }
    }

    fn assert_failed(&mut self, env: &mut Env, e: &Expr) -> Halt {
        let mut d = Diag::new(
            spec_lang_diag::Severity::Failure,
            "F-TEST",
            format!("assert {} is false", self.prog.snippet(e.span)),
        )
        .with_span(e.span);
        if let ExprKind::Compare(l, rest) = &e.kind
            && let [(CmpOp::Eq, r)] = rest.as_slice()
            && let (Ok(a), Ok(b)) = (self.eval(env, l), self.eval(env, r))
        {
            d = d.with_expected(show(self.prog, &b), show(self.prog, &a));
        }
        Halt::Check(Box::new(d))
    }

    /// A test step `subject -> value;` or `subject -> fail E;`.
    fn expect(&mut self, env: &mut Env, subject: &Expr, expect: &Expect, span: spec_lang_syntax::Span) -> Halted<()> {
        let got = match self.eval(env, subject) {
            Ok(v) => Ok(v),
            Err(Halt::Fail(f)) => Err(f),
            Err(h) => return Err(h),
        };
        let wanted = match expect {
            Expect::Value(e) => Ok(self.eval(env, e)?),
            Expect::Fail(f) => Err(Rc::new(Failure { name: f.name.clone(), data: self.eval_all(env, &f.args)? })),
        };
        let ok = match (&got, &wanted) {
            (Ok(a), Ok(b)) => a == b,
            (Err(a), Err(b)) => a.name == b.name && (b.data.is_empty() || a.data == b.data),
            _ => false,
        };
        if ok {
            return Ok(());
        }
        let text = |r: &Result<Value, Rc<Failure>>| match r {
            Ok(v) => show(self.prog, v),
            Err(f) => show(self.prog, &Value::Failure(f.clone())),
        };
        let d = Diag::new(
            spec_lang_diag::Severity::Failure,
            "F-TEST",
            format!("{} gave {}", self.prog.snippet(subject.span), text(&got)),
        )
        .with_span(span)
        .with_expected(text(&wanted), text(&got));
        Err(Halt::Check(Box::new(d)))
    }

    /// The value of a place's root: a state, or a `var`.
    fn root(&self, env: &Env, p: &Place) -> Halted<Value> {
        match &p.root {
            PlaceRoot::State(s) => self.state(*s, p.span),
            PlaceRoot::Local { name, .. } => {
                env.get(name).cloned().ok_or_else(|| runtime(p.span, format!("`{name}` has no value")))
            }
        }
    }

    /// The keys of a place, evaluated left to right.
    fn keys(&mut self, env: &mut Env, p: &Place) -> Halted<Vec<Key>> {
        p.path
            .iter()
            .map(|step| match step {
                PlaceStep::Field(f) => Ok(Key::Field(f.clone())),
                PlaceStep::Index(k) => Ok(Key::Index(self.eval(env, k)?)),
            })
            .collect()
    }

    /// The part of `v` the keys lead to.
    fn read(&mut self, mut v: Value, keys: &[Key], span: spec_lang_syntax::Span) -> Halted<Value> {
        for k in keys {
            v = match k {
                Key::Field(f) => self.prop(v, f, span)?,
                Key::Index(k) => self.index(&v, k, span)?,
            };
        }
        Ok(v)
    }

    /// Write `v` at a place, as an obligation of every declared type on the
    /// way (O-Sub): the value and a map's key meet theirs, and the value made
    /// holds the claims of what encloses the place. Only then is it stored.
    fn assign(&mut self, env: &mut Env, p: &Place, keys: &[Key], v: Value) -> Halted<()> {
        let root = self.root(env, p)?;
        let types = self.place_types(p, &root, keys);
        let key = keys.last().and_then(|k| match k {
            Key::Index(k) => types.key.map(|ty| (ty, k)),
            Key::Field(_) => None,
        });
        for (ty, v) in types.value.map(|ty| (ty, &v)).into_iter().chain(key) {
            if let Some(reason) = self.conform(v, ty)? {
                return Err(Diag::error(
                    "E-CLAIM",
                    p.span,
                    format!("a write to {} breaks its type {}: {reason}", self.place_name(p), show_ty(self.prog, ty)),
                )
                .with_expected(show_ty(self.prog, ty), show(self.prog, v))
                .into());
            }
        }
        let new = self.update(root, keys, v, p.span)?;
        for (depth, claim) in &types.around {
            let part = self.read(new.clone(), &keys[..*depth], p.span)?;
            if let Some(reason) = self.claim(&part, claim)? {
                return Err(Diag::error(
                    "E-CLAIM",
                    p.span,
                    format!("a write to {} breaks a claim around it: {reason}", self.place_name(p)),
                )
                .with_expected(self.prog.snippet(claim.expr.span), show(self.prog, &part))
                .into());
            }
        }
        match &p.root {
            PlaceRoot::State(s) => self.world.states[s.index()] = new,
            PlaceRoot::Local { name, .. } => {
                env.set(name, new);
            }
        }
        Ok(())
    }

    fn place_name(&self, p: &Place) -> String {
        match &p.root {
            PlaceRoot::State(s) => self.prog.qualified(&self.prog.state(*s).info),
            PlaceRoot::Local { name, .. } => format!("`{name}`"),
        }
    }

    /// The declared types a write at a place keeps. The root's is written on
    /// its `state` or `var`; a record's field has its own wherever the record
    /// is, so where no type is written the walk asks the value.
    fn place_types<'a>(&self, p: &'a Place, root: &Value, keys: &[Key]) -> PlaceTypes<'a>
    where
        'p: 'a,
    {
        let prog: &'a Program = self.prog;
        let mut value = match &p.root {
            PlaceRoot::State(s) => Some(&prog.state(*s).ty),
            PlaceRoot::Local { ty, .. } => ty.as_ref(),
        };
        let mut at = Some(root.clone());
        let mut key = None;
        let mut around = Vec::new();
        for (depth, k) in keys.iter().enumerate() {
            let (inner, claims) = value.map_or((None, Vec::new()), |t| {
                let (inner, claims) = open(prog, t);
                (Some(inner), claims)
            });
            around.push(claims.into_iter().map(|c| (depth, c)).collect::<Vec<_>>());
            (key, value) = match (k, inner, &at) {
                (Key::Index(_), Some(Ty::Map(k, v)), _) => (Some(&**k), Some(&**v)),
                (Key::Index(_), Some(Ty::List(v)), _) => (None, Some(&**v)),
                (Key::Field(f), Some(Ty::Named(t)), _) | (Key::Field(f), None, Some(Value::Record(t, _))) => {
                    (None, field_ty(prog, *t, f))
                }
                _ => (None, None),
            };
            at = at.and_then(|v| part(prog, &v, k));
        }
        PlaceTypes { value, key, around: around.into_iter().rev().flatten().collect() }
    }

    fn update(&self, cur: Value, keys: &[Key], v: Value, span: spec_lang_syntax::Span) -> Halted<Value> {
        let Some((k, rest)) = keys.split_first() else {
            return Ok(v);
        };
        match (cur, k) {
            (Value::Map(m), Key::Index(key)) => {
                let mut m = m;
                let inner = if rest.is_empty() {
                    v
                } else {
                    let old = m.get(key).cloned().ok_or_else(Halt::missing)?;
                    self.update(old, rest, v, span)?
                };
                Rc::make_mut(&mut m).insert(key.clone(), inner);
                Ok(Value::Map(m))
            }
            (Value::List(xs), Key::Index(Value::Int(i))) => {
                let mut xs = xs;
                let i = usize::try_from(*i).ok().filter(|i| *i < xs.len()).ok_or_else(Halt::missing)?;
                let inner = self.update(xs[i].clone(), rest, v, span)?;
                Rc::make_mut(&mut xs)[i] = inner;
                Ok(Value::List(xs))
            }
            (Value::Record(t, fs), Key::Field(f)) => {
                let TypeDef::Record(fields) = &self.prog.ty(t).def else {
                    return Err(runtime(span, "not a record"));
                };
                let i =
                    fields.iter().position(|x| &x.name == f).ok_or_else(|| runtime(span, format!("no field `{f}`")))?;
                let mut fs = fs;
                let inner = self.update(fs[i].clone(), rest, v, span)?;
                Rc::make_mut(&mut fs)[i] = inner;
                Ok(Value::Record(t, fs))
            }
            (cur, _) => Err(runtime(span, format!("cannot write inside {}", show(self.prog, &cur)))),
        }
    }

    fn mutated(&mut self, cur: Value, op: MutOp, args: Vec<Value>, span: spec_lang_syntax::Span) -> Halted<Value> {
        match (cur, op, args.as_slice()) {
            (Value::List(xs), MutOp::Push, [x]) => {
                let mut xs = xs;
                Rc::make_mut(&mut xs).push(x.clone());
                Ok(Value::List(xs))
            }
            (Value::List(xs), MutOp::Insert, [Value::Int(at), x]) => {
                let mut xs = xs;
                let at = usize::try_from(*at).ok().filter(|i| *i <= xs.len()).ok_or_else(Halt::missing)?;
                Rc::make_mut(&mut xs).insert(at, x.clone());
                Ok(Value::List(xs))
            }
            (Value::List(xs), MutOp::Remove, [Value::Int(at)]) => {
                let mut xs = xs;
                let at = usize::try_from(*at).ok().filter(|i| *i < xs.len()).ok_or_else(Halt::missing)?;
                Rc::make_mut(&mut xs).remove(at);
                Ok(Value::List(xs))
            }
            (Value::Set(xs), MutOp::Insert, [x]) => {
                self.need_comparable(x, span)?;
                let mut xs = xs;
                Rc::make_mut(&mut xs).insert(x.clone());
                Ok(Value::Set(xs))
            }
            (Value::Set(xs), MutOp::Remove, [x]) => {
                let mut xs = xs;
                Rc::make_mut(&mut xs).remove(x);
                Ok(Value::Set(xs))
            }
            (Value::Map(m), MutOp::Remove, [k]) => {
                let mut m = m;
                Rc::make_mut(&mut m).remove(k);
                Ok(Value::Map(m))
            }
            (cur, op, _) => Err(Diag::error(
                "E-TYPE-MISMATCH",
                span,
                format!("`{op:?}` with these arguments does not apply to {}", show(self.prog, &cur)),
            )
            .into()),
        }
    }
}

/// One step into a place.
enum Key {
    Field(String),
    Index(Value),
}

/// What a write at a place must keep.
struct PlaceTypes<'a> {
    /// The type of the written value.
    value: Option<&'a Ty>,
    /// The type of the map key the place ends in.
    key: Option<&'a Ty>,
    /// The claims of the places around it: each holds of what the first `depth` keys lead to. Innermost first.
    around: Vec<(usize, &'a Claim)>,
}

fn field_ty<'a>(prog: &'a Program, t: TypeId, name: &str) -> Option<&'a Ty> {
    match &prog.ty(t).def {
        TypeDef::Record(fields) => fields.iter().find(|f| f.name == name).map(|f| &f.ty),
        _ => None,
    }
}

/// The part of `v` one key leads to, if it is there.
fn part(prog: &Program, v: &Value, k: &Key) -> Option<Value> {
    match (v, k) {
        (Value::Record(t, xs), Key::Field(f)) => match &prog.ty(*t).def {
            TypeDef::Record(fields) => xs.get(fields.iter().position(|x| x.name == *f)?).cloned(),
            _ => None,
        },
        (Value::Map(m), Key::Index(k)) => m.get(k).cloned(),
        (Value::List(xs), Key::Index(Value::Int(i))) => xs.get(usize::try_from(*i).ok()?).cloned(),
        _ => None,
    }
}
