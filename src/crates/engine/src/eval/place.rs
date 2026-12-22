//! Places: reading what one holds, and writing it as an obligation of every type around it.

use super::{Env, runtime};
use crate::display::{show, show_ty};
use crate::error::{Halt, Halted};
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_diag::Diag;
use spec_lang_ir::*;
use std::borrow::Cow;
use std::rc::Rc;

impl<'p> Interp<'p> {
    /// The value of a place's root: a state, or a `var`.
    pub(super) fn root(&self, env: &Env, p: &Place) -> Halted<Value> {
        match &p.root {
            PlaceRoot::State(s) => self.state(*s, p.span),
            PlaceRoot::Local { name, .. } => {
                env.get(name).cloned().ok_or_else(|| runtime(p.span, format!("`{name}` has no value")))
            }
            PlaceRoot::Device(d) => self.registers(*d, p.span),
        }
    }

    /// The keys of a place, evaluated left to right.
    pub(super) fn keys(&mut self, env: &mut Env, p: &Place) -> Halted<Vec<Key>> {
        p.path
            .iter()
            .map(|step| match step {
                PlaceStep::Field(f) => Ok(Key::Field(f.clone())),
                PlaceStep::Index(k) => Ok(Key::Index(self.eval(env, k)?)),
            })
            .collect()
    }

    /// The part of `v` the keys lead to.
    pub(super) fn read(&mut self, mut v: Value, keys: &[Key], span: spec_lang_syntax::Span) -> Halted<Value> {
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
    pub(super) fn assign(&mut self, env: &mut Env, p: &Place, keys: &[Key], v: Value) -> Halted<()> {
        let root = self.root(env, p)?;
        let types = self.place_types(env, p, &root, keys);
        let key = keys.last().and_then(|k| match k {
            Key::Index(k) => types.key.map(|ty| (ty, k)),
            Key::Field(_) => None,
        });
        for (ty, v) in types.value.map(|ty| (ty, &v)).into_iter().chain(key) {
            if let Some(reason) = self.conform(v, &ty)? {
                return Err(Diag::error(
                    "E-CLAIM",
                    p.span,
                    format!("a write to {} breaks its type {}: {reason}", self.place_name(p), show_ty(self.prog, &ty)),
                )
                .with_expected(show_ty(self.prog, &ty), show(self.prog, v))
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
                .with_expected(self.prog.snippet(self.prog.claim(claim.id).expr.span), show(self.prog, &part))
                .into());
            }
        }
        match &p.root {
            PlaceRoot::State(s) => {
                self.world.states[s.index()] = new;
                self.moved(*s, p.span)?;
            }
            PlaceRoot::Local { name, .. } => {
                env.set(name, new);
            }
            PlaceRoot::Device(d) => self.set_registers(*d, new, p.span)?,
        }
        Ok(())
    }

    fn place_name(&self, p: &Place) -> String {
        match &p.root {
            PlaceRoot::State(s) => self.prog.qualified(&self.prog.state(*s).info),
            PlaceRoot::Local { name, .. } => format!("`{name}`"),
            PlaceRoot::Device(d) => self.prog.qualified(&self.prog.device(*d).info),
        }
    }

    /// The declared types a write at a place keeps. The root's is written on
    /// its `state` or `var`; a record's field has its own wherever the record
    /// is, so where no type is written the walk asks the value.
    fn place_types<'a>(&self, env: &Env, p: &'a Place, root: &Value, keys: &[Key]) -> PlaceTypes<'a>
    where
        'p: 'a,
    {
        let prog: &'a Program = self.prog;
        let mut value = match &p.root {
            PlaceRoot::State(s) => Some(Cow::Borrowed(&prog.state(*s).ty)),
            PlaceRoot::Local { ty, .. } => ty.as_ref().map(|ty| env.ty(ty)),
            PlaceRoot::Device(d) => Some(Cow::Owned(Ty::Named(prog.device(*d).ty, Vec::new()))),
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
                (Key::Index(_), Some(t), _) => (within(&t, Ty::key), within(&t, Ty::item)),
                (Key::Field(f), Some(t), _) => match &*t {
                    Ty::Named(id, args) => (None, field_ty(prog, *id, f).map(|ty| ty.subst(args))),
                    _ => (None, None),
                },
                (Key::Field(f), None, Some(Value::Record(t, _))) => (None, field_ty(prog, *t, f).map(Cow::Borrowed)),
                (Key::Index(_) | Key::Field(_), None, _) => (None, None),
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

    pub(super) fn mutated(
        &mut self,
        cur: Value,
        op: MutOp,
        args: Vec<Value>,
        span: spec_lang_syntax::Span,
    ) -> Halted<Value> {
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
pub(super) enum Key {
    Field(String),
    Index(Value),
}

/// What a write at a place must keep.
struct PlaceTypes<'a> {
    /// The type of the written value.
    value: Option<Cow<'a, Ty>>,
    /// The type of the map key the place ends in.
    key: Option<Cow<'a, Ty>>,
    /// The claims of the places around it: each holds of what the first `depth` keys lead to. Innermost first.
    around: Vec<(usize, ClaimUse)>,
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
