//! Places: reading what one holds, and writing it as an obligation of every type around it.

use super::ops::{outside, place_of};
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
                env.get(*name).cloned().ok_or_else(|| runtime(p.span, format!("`{name}` has no value")))
            }
            PlaceRoot::Device(d) => self.registers(*d, p.span),
        }
    }

    /// `@given(seats[1] -> Free)`: the place holds `value` from here on. The keys that lead to it.
    pub fn give(&mut self, p: &Place, value: &Expr) -> Halted<Vec<Key>> {
        let mut env = Env::default();
        let keys = self.keys(&mut env, p)?;
        let v = self.eval(&mut env, value)?;
        self.assign(&mut env, p, &keys, v)?;
        Ok(keys)
    }

    /// The keys of a place, evaluated left to right.
    pub(crate) fn keys(&mut self, env: &mut Env, p: &Place) -> Halted<Vec<Key>> {
        p.path
            .iter()
            .map(|step| match step {
                PlaceStep::Field(f) => Ok(Key::Field(*f)),
                PlaceStep::Index(k) => Ok(Key::Index(self.eval(env, k)?)),
            })
            .collect()
    }

    /// The part of `v` the keys lead to.
    pub(super) fn read(&mut self, mut v: Value, keys: &[Key], span: spec_lang_syntax::Span) -> Halted<Value> {
        for k in keys {
            v = match k {
                Key::Field(f) => self.prop(v, *f, span)?,
                Key::Index(k) => self.index(&v, k, span)?,
            };
        }
        Ok(v)
    }

    /// Write `v` at a place, as an obligation of every declared type on the
    /// way (O-Sub): the value and a map's key meet theirs, and the value made
    /// holds the claims of what encloses the place. Only then is it stored.
    pub(crate) fn assign(&mut self, env: &mut Env, p: &Place, keys: &[Key], v: Value) -> Halted<()> {
        let prog = self.prog;
        if let (PlaceRoot::Local { name, ty: None }, []) = (&p.root, keys)
            && let Some(at) = env.slot(*name)
        {
            *at = v;
            return Ok(());
        }
        let root = self.root(env, p)?;
        let types = self.place_types(env, p, &root, keys);
        let key = keys.last().and_then(|k| match k {
            Key::Index(k) => types.key.map(|ty| (ty, k)),
            Key::Field(_) => None,
        });
        for (ty, v) in types.value.map(|ty| (ty, &v)).into_iter().chain(key) {
            if let Some(reason) = self.conform(v, &ty, self.labels.at(p.span))? {
                return Err(Diag::error(
                    "E-CLAIM",
                    p.span,
                    format!("a write to {} breaks its type {}: {reason}", self.place_name(p), show_ty(self.prog, &ty)),
                )
                .with_expected(show_ty(self.prog, &ty), self.told(p.span, v))
                .into());
            }
        }
        if types.around.is_empty()
            && let Some(at) = self.slot(env, p)
        {
            drop(root);
            return put(prog, at, keys, v, p.span);
        }
        let mut new = root;
        put(prog, &mut new, keys, v, p.span)?;
        for (depth, claim) in &types.around {
            let part = self.read(new.clone(), &keys[..*depth], p.span)?;
            if let Some(reason) = self.claim(&part, claim, self.labels.at(p.span))? {
                return Err(Diag::error(
                    "E-CLAIM",
                    p.span,
                    format!("a write to {} breaks a claim around it: {reason}", self.place_name(p)),
                )
                .with_expected(self.prog.snippet(self.prog.claim(claim.id).expr.span), self.told(p.span, &part))
                .into());
            }
        }
        match (&p.root, self.slot(env, p)) {
            (PlaceRoot::Device(d), _) => self.set_registers(*d, new, p.span),
            (_, Some(at)) => {
                *at = new;
                Ok(())
            }
            (_, None) => Err(runtime(p.span, "a write before the world exists")),
        }
    }

    /// `place.push(x)`, `place.insert(..)`, `place.remove(k)`: [`Self::assign`] of the value they leave. A place with
    /// nothing to keep is changed where it is, so that `n` pushes are not `n` copies.
    pub(super) fn mutate(
        &mut self,
        env: &mut Env,
        p: &Place,
        keys: &[Key],
        op: MutOp,
        args: Vec<Value>,
        span: spec_lang_syntax::Span,
    ) -> Halted<()> {
        if let (MutOp::Insert, [x]) = (op, args.as_slice()) {
            self.need_comparable(x, span)?;
        }
        let root = self.root(env, p)?;
        let types = self.place_types(env, p, &root, keys);
        let prog = self.prog;
        let kept = |t: &Option<Cow<'_, Ty>>| t.as_ref().is_some_and(|t| is_refined(prog, t));
        if !kept(&types.value)
            && !kept(&types.key)
            && types.around.is_empty()
            && let Some(at) = self.slot(env, p)
        {
            drop(root);
            return mutated(prog, part_mut(prog, at, keys, p.span)?, op, args, span);
        }
        let mut new = self.read(root, keys, p.span)?;
        mutated(prog, &mut new, op, args, span)?;
        self.assign(env, p, keys, new)
    }

    /// Where the root of a place is kept. The registers of a device are written, never changed where they are.
    fn slot<'v>(&'v mut self, env: &'v mut Env, p: &Place) -> Option<&'v mut Value> {
        match &p.root {
            PlaceRoot::State(s) => self.world.states.get_mut(s.index()),
            PlaceRoot::Local { name, .. } => env.slot(*name),
            PlaceRoot::Device(_) => None,
        }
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
        let mut key = None;
        let mut around = Vec::new();
        for (depth, k) in keys.iter().enumerate() {
            let known = value.or_else(|| self.layout_at(root, &keys[..depth]).map(Cow::Owned));
            let (inner, claims) = known.map_or((None, Vec::new()), |t| {
                let (inner, claims) = open(prog, t);
                (Some(inner), claims)
            });
            around.push(claims.into_iter().map(|c| (depth, c)).collect::<Vec<_>>());
            (key, value) = match (k, inner) {
                (Key::Index(_), Some(t)) => within_type(prog, &t, None),
                (Key::Field(f), Some(t)) => within_type(prog, &t, Some(*f)),
                (Key::Field(f), None) => match keys[..depth].iter().try_fold(root.clone(), |v, k| part(prog, &v, k)) {
                    Some(Value::Record(t, _)) => (None, field_ty(prog, t, *f).map(Cow::Borrowed)),
                    _ => (None, None),
                },
                (Key::Index(_), None) => (None, None),
            };
        }
        PlaceTypes { value, key, around: around.into_iter().rev().flatten().collect() }
    }

    /// The type of what `keys` lead to in `root`, if that is a record of a layout: what its parts come to is asked
    /// wherever it stands, also where no type is written.
    fn layout_at(&self, root: &Value, keys: &[Key]) -> Option<Ty> {
        if self.prog.layouts.is_empty() {
            return None;
        }
        match keys.iter().try_fold(root.clone(), |v, k| part(self.prog, &v, k))? {
            Value::Record(t, _) => self.prog.layout_of(t).map(|_| Ty::Named(t, Vec::new())),
            _ => None,
        }
    }
}

/// The types that one step into a value of the type `t`, which is no alias and has no claim, leads to: that of the key it
/// is found by in a map, and that of what is there. `field`: the step goes to that one, else to an entry or an item.
pub(crate) fn within_type<'a>(
    prog: &'a Program,
    t: &Cow<'a, Ty>,
    field: Option<Name>,
) -> (Option<Cow<'a, Ty>>, Option<Cow<'a, Ty>>) {
    match (field, &**t) {
        (None, _) => (within(t, Ty::key), within(t, Ty::item)),
        (Some(f), Ty::Named(id, args)) => (None, field_ty(prog, *id, f).map(|ty| ty.subst(args))),
        (Some(_), _) => (None, None),
    }
}

/// Writes `v` where `keys` lead in `at`.
pub(crate) fn put(prog: &Program, at: &mut Value, keys: &[Key], v: Value, span: spec_lang_syntax::Span) -> Halted<()> {
    let Some((last, path)) = keys.split_last() else {
        *at = v;
        return Ok(());
    };
    match (part_mut(prog, at, path, span)?, last) {
        // A key that is not there is added.
        (Value::Map(m), Key::Index(key)) => {
            Rc::make_mut(m).insert(key.clone(), v);
        }
        (holder, last) => *part_mut(prog, holder, std::slice::from_ref(last), span)? = v,
    }
    Ok(())
}

/// The part of `v` the keys lead to, to be changed there. What `v` shares with another value it stops sharing.
pub(crate) fn part_mut<'v>(
    prog: &Program,
    v: &'v mut Value,
    keys: &[Key],
    span: spec_lang_syntax::Span,
) -> Halted<&'v mut Value> {
    let mut at = v;
    for k in keys {
        at = match (at, k) {
            (Value::Map(m), Key::Index(key)) => Rc::make_mut(m).get_mut(key).ok_or_else(Halt::missing)?,
            (Value::List(xs), Key::Index(Value::Int(i))) => {
                let i = usize::try_from(*i).ok().filter(|i| *i < xs.len()).ok_or_else(Halt::missing)?;
                &mut Rc::make_mut(xs)[i]
            }
            (Value::Array(xs), Key::Index(Value::Int(i) | Value::Word(_, i))) => {
                let i = place_of(*i, xs.len()).ok_or_else(|| outside(*i, xs.len(), span))?;
                &mut Rc::make_mut(xs)[i]
            }
            (Value::Record(t, fs), Key::Field(f)) => {
                let i = field_index(prog, *t, *f).ok_or_else(|| runtime(span, format!("no field `{f}`")))?;
                &mut Rc::make_mut(fs)[i]
            }
            (other, _) => return Err(runtime(span, format!("cannot write inside {}", show(prog, other)))),
        };
    }
    Ok(at)
}

pub(crate) fn mutated(
    prog: &Program,
    at: &mut Value,
    op: MutOp,
    args: Vec<Value>,
    span: spec_lang_syntax::Span,
) -> Halted<()> {
    let place = |i: &i128, end: usize| usize::try_from(*i).ok().filter(|i| *i < end).ok_or_else(Halt::missing);
    match (at, op, args.as_slice()) {
        (Value::List(xs), MutOp::Push, [x]) => Rc::make_mut(xs).push(x.clone()),
        (Value::List(xs), MutOp::Insert, [Value::Int(i), x]) => {
            let i = place(i, xs.len() + 1)?;
            Rc::make_mut(xs).insert(i, x.clone());
        }
        (Value::List(xs), MutOp::Remove, [Value::Int(i)]) => {
            let i = place(i, xs.len())?;
            Rc::make_mut(xs).remove(i);
        }
        (Value::Set(xs), MutOp::Insert, [x]) => {
            Rc::make_mut(xs).insert(x.clone());
        }
        (Value::Set(xs), MutOp::Remove, [x]) => {
            Rc::make_mut(xs).remove(x);
        }
        (Value::Map(m), MutOp::Remove, [k]) => {
            Rc::make_mut(m).remove(k);
        }
        (at, op, _) => {
            let text = format!("`{op:?}` with these arguments does not apply to {}", show(prog, at));
            return Err(Diag::error("E-TYPE-MISMATCH", span, text).into());
        }
    }
    Ok(())
}

/// One step into a place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Key {
    Field(Name),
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

fn field_index(prog: &Program, t: TypeId, name: Name) -> Option<usize> {
    match &prog.ty(t).def {
        TypeDef::Record(fields) => fields.iter().position(|f| f.name == name),
        _ => None,
    }
}

fn field_ty(prog: &Program, t: TypeId, name: Name) -> Option<&Ty> {
    match &prog.ty(t).def {
        TypeDef::Record(fields) => fields.iter().find(|f| f.name == name).map(|f| &f.ty),
        _ => None,
    }
}

/// The part of `v` one key leads to, if it is there.
pub(crate) fn part(prog: &Program, v: &Value, k: &Key) -> Option<Value> {
    match (v, k) {
        (Value::Record(t, xs), Key::Field(f)) => xs.get(field_index(prog, *t, *f)?).cloned(),
        (Value::Map(m), Key::Index(k)) => m.get(k).cloned(),
        (Value::List(xs), Key::Index(Value::Int(i))) => xs.get(usize::try_from(*i).ok()?).cloned(),
        (Value::Array(xs), Key::Index(Value::Int(i) | Value::Word(_, i))) => xs.get(place_of(*i, xs.len())?).cloned(),
        _ => None,
    }
}
