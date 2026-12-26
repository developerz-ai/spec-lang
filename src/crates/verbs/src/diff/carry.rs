//! A value of one program as a value of the other.
//!
//! What a value is of is numbered by each program for itself, and a type may have another shape. A value goes over when
//! the other program has a place for all of it; a field that is new takes its default, and one that is gone may be left
//! out only where it holds its default. To compare two values, each is cut down to what both programs have a place for.

use super::ask::params_of;
use super::pair::{Pairs, Part, Which, fields, matched, params};
use spec_lang_engine::{Failure, Interp, RangeValue, Value, World};
use spec_lang_ir::*;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// Why a value has no counterpart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Lost(pub(super) String);

type Carried<T> = Result<T, Lost>;

/// Marks a type or a variant that only the old program has, so that no value of the new one equals it.
const GONE: u32 = 1 << 31;

/// How the records and sums of the two programs fit.
#[derive(Debug)]
pub(super) struct Shapes<'p> {
    pairs: &'p Pairs<'p>,
    of: [BTreeMap<TypeId, Shape>; 2],
    /// While [`Shapes::leaving_out`] runs.
    leaves_out: Cell<bool>,
}

/// A type of one program in the other. A record has one variant.
#[derive(Debug)]
struct Shape {
    to: TypeId,
    variants: Vec<Option<Parts>>,
}

#[derive(Debug)]
struct Parts {
    tag: u32,
    /// For each field there, where it comes from.
    fields: Vec<Comes>,
    /// The fields here that have no place there: number, name, default.
    left: Vec<(usize, String, Option<Value>)>,
}

#[derive(Debug)]
enum Comes {
    Field(usize),
    Default(Value),
    /// A field without a default, by its name.
    Nowhere(String),
}

impl<'p> Shapes<'p> {
    /// `its` are at the initial worlds: they evaluate the defaults.
    pub(super) fn of(pairs: &'p Pairs<'p>, its: &mut [Interp<'p>; 2]) -> Self {
        let mut of = [BTreeMap::new(), BTreeMap::new()];
        for [a, b] in pairs.all() {
            let (DeclRef::Type(a), DeclRef::Type(b)) = (a, b) else { continue };
            let [old, new] = pairs.programs;
            let (olds, news) = match (&old.ty(a).def, &new.ty(b).def) {
                (TypeDef::Record(x), TypeDef::Record(y)) => (vec![x.as_slice()], vec![y.as_slice()]),
                (TypeDef::Sum(x), TypeDef::Sum(y)) => {
                    (x.iter().map(|v| v.fields.as_slice()).collect(), y.iter().map(|v| v.fields.as_slice()).collect())
                }
                _ => continue,
            };
            let mut there: Vec<Option<Parts>> = olds.iter().map(|_| None).collect();
            let mut back: Vec<Option<Parts>> = news.iter().map(|_| None).collect();
            for (i, j) in variants(pairs, a, b) {
                let (Some(x), Some(y)) = (olds.get(i), news.get(j)) else { continue };
                let same = matched(&fields(old, x), &fields(new, y));
                let turned: Vec<(usize, usize)> = same.iter().map(|(i, j)| (*j, *i)).collect();
                there[i] = Some(parts(j, &same, x, y, its, Which::Old));
                back[j] = Some(parts(i, &turned, y, x, its, Which::New));
            }
            of[0].insert(a, Shape { to: b, variants: there });
            of[1].insert(b, Shape { to: a, variants: back });
        }
        Shapes { pairs, of, leaves_out: Cell::new(false) }
    }

    /// What `carry` gives, where a state or a field that the other program does not know is left out: it stands there as
    /// if nobody had thought of it.
    pub(super) fn leaving_out<T>(&self, carry: impl FnOnce() -> T) -> T {
        let before = self.leaves_out.replace(true);
        let out = carry();
        self.leaves_out.set(before);
        out
    }

    /// The value the other program has for `v`.
    pub(super) fn carry(&self, from: Which, v: &Value) -> Carried<Value> {
        match v {
            Value::Record(t, xs) => {
                let (to, parts) = self.parts(from, *t, 0)?;
                Ok(Value::Record(to, Rc::from(self.fields(from, *t, parts, xs)?)))
            }
            Value::Variant(t, tag, xs) if self.is_core(from, *t) => {
                let to = self.pairs.type_of(from, *t).unwrap_or(*t);
                Ok(Value::Variant(to, *tag, xs.iter().map(|x| self.carry(from, x)).collect::<Result<_, _>>()?))
            }
            Value::Variant(t, tag, xs) => {
                let (to, parts) = self.parts(from, *t, *tag)?;
                Ok(Value::Variant(to, parts.tag, Rc::from(self.fields(from, *t, parts, xs)?)))
            }
            Value::Failure(f) => {
                let ty = f.ty.map(|t| self.pairs.type_of(from, t).ok_or_else(|| self.no_type(from, t))).transpose()?;
                let name =
                    ty.map_or_else(|| f.name.clone(), |t| self.pairs.program(from.other()).ty(t).info.name.clone());
                let data = f.data.iter().map(|x| self.carry(from, x)).collect::<Result<_, _>>()?;
                Ok(Value::Failure(Rc::new(Failure { name, ty, data })))
            }
            v => inside(v, &mut |x| self.carry(from, x)),
        }
    }

    /// The part of `v` that both programs have a place for, as the new one numbers it.
    pub(super) fn shared(&self, from: Which, v: &Value) -> Carried<Value> {
        let all =
            |xs: &mut dyn Iterator<Item = &Value>| xs.map(|x| self.shared(from, x)).collect::<Result<Vec<_>, _>>();
        match v {
            Value::Record(t, xs) => {
                let (t, _, kept) = self.kept(from, *t, 0, xs.len());
                Ok(Value::Record(t, Rc::from(all(&mut kept.iter().filter_map(|i| xs.get(*i)))?)))
            }
            Value::Variant(t, tag, xs) if self.is_core(from, *t) => {
                Ok(Value::Variant(self.pairs.program(Which::New).option_type, *tag, Rc::from(all(&mut xs.iter())?)))
            }
            Value::Variant(t, tag, xs) => {
                let (t, tag, kept) = self.kept(from, *t, *tag, xs.len());
                Ok(Value::Variant(t, tag, Rc::from(all(&mut kept.iter().filter_map(|i| xs.get(*i)))?)))
            }
            Value::Failure(f) => {
                let renamed = f.ty.filter(|_| from == Which::Old).and_then(|t| self.pairs.type_of(from, t));
                let name =
                    renamed.map_or_else(|| f.name.clone(), |t| self.pairs.program(Which::New).ty(t).info.name.clone());
                Ok(Value::Failure(Rc::new(Failure { name, ty: None, data: all(&mut f.data.iter())? })))
            }
            v => inside(v, &mut |x| self.shared(from, x)),
        }
    }

    /// The world of the other program in which every state that both have holds what it holds in `w`. A state that only
    /// one of them has is as `at_first` in both.
    pub(super) fn world(&self, from: Which, w: &World, at_first: &[World; 2]) -> Carried<World> {
        let mut states = at_first[from.other().i()].states.clone();
        for ((i, v), initial) in (0..).zip(&w.states).zip(&at_first[from.i()].states) {
            match self.pairs.state(from, StateId(i)).and_then(|there| states.get_mut(there.index())) {
                Some(slot) => *slot = self.carry(from, v)?,
                None if v == initial || self.leaves_out.get() => {}
                None => {
                    let name = &self.pairs.program(from).state(StateId(i)).info.name;
                    return Err(Lost(format!("there is no state `{name}`")));
                }
            }
        }
        let mut world = World::new(states);
        for (ty, owned) in w.live.iter() {
            let to = self.pairs.type_of(from, *ty).ok_or_else(|| self.no_type(from, *ty))?;
            owned.iter().try_for_each(|v| self.carry(from, v).map(|v| world.owns(to, v)))?;
        }
        Ok(world)
    }

    /// `Option` and `Result`, which every program has alike.
    fn is_core(&self, from: Which, t: TypeId) -> bool {
        let p = self.pairs.program(from);
        t == p.option_type || t == p.result_type
    }

    fn no_type(&self, from: Which, t: TypeId) -> Lost {
        Lost(format!("there is no `{}`", self.pairs.program(from).ty(t).info.name))
    }

    fn parts(&self, from: Which, t: TypeId, tag: u32) -> Carried<(TypeId, &Parts)> {
        let shape = self.of[from.i()].get(&t).ok_or_else(|| self.no_type(from, t))?;
        let parts = shape.variants.get(tag as usize).and_then(Option::as_ref);
        let parts = parts.ok_or_else(|| Lost(format!("there is no `{}`", self.name(from, t, tag))))?;
        Ok((shape.to, parts))
    }

    /// What a value of `t` is called: its variant, or the record.
    fn name(&self, which: Which, t: TypeId, tag: u32) -> &str {
        let decl = self.pairs.program(which).ty(t);
        match &decl.def {
            TypeDef::Sum(vs) => vs.get(tag as usize).map_or(&decl.info.name, |v| &v.name),
            _ => &decl.info.name,
        }
    }

    fn fields(&self, from: Which, t: TypeId, parts: &Parts, xs: &[Value]) -> Carried<Vec<Value>> {
        let of = &self.pairs.program(from).ty(t).info.name;
        let is_set = |(i, _, default): &&(usize, String, Option<Value>)| xs.get(*i) != default.as_ref();
        if let Some((_, name, _)) = parts.left.iter().find(is_set).filter(|_| !self.leaves_out.get()) {
            return Err(Lost(format!("there is no `{name}` in `{of}`")));
        }
        let each = parts.fields.iter().map(|f| match f {
            Comes::Field(i) => {
                xs.get(*i).map_or_else(|| Err(Lost(format!("`{of}` is cut short"))), |x| self.carry(from, x))
            }
            Comes::Default(v) => Ok(v.clone()),
            Comes::Nowhere(name) => Err(Lost(format!("`{of}` needs `{name}`"))),
        });
        each.collect()
    }

    /// The type, the variant and the places of the fields that both programs have, in the order of the new one.
    fn kept(&self, from: Which, t: TypeId, tag: u32, n: usize) -> (TypeId, u32, Vec<usize>) {
        let here = self.of[from.i()].get(&t);
        let parts = here.and_then(|s| Some((s.to, s.variants.get(tag as usize)?.as_ref()?)));
        let taken = |f: &Comes| if let Comes::Field(i) = f { Some(*i) } else { None };
        match (from, parts) {
            (Which::Old, Some((to, parts))) => (to, parts.tag, parts.fields.iter().filter_map(taken).collect()),
            (Which::Old, None) => (here.map_or(TypeId(t.0 | GONE), |s| s.to), tag | GONE, (0..n).collect()),
            (Which::New, None) => (t, tag, (0..n).collect()),
            (Which::New, Some((_, parts))) => {
                let mut kept: Vec<usize> = parts.fields.iter().filter_map(taken).collect();
                kept.sort_unstable();
                (t, tag, kept)
            }
        }
    }

    /// What is different about two types in words: fields and variants that are new, gone, or taken to be renamed.
    pub(super) fn said(&self, old: TypeId, new: TypeId) -> Vec<String> {
        let [p, q] = self.pairs.programs;
        match (&p.ty(old).def, &q.ty(new).def) {
            (TypeDef::Record(x), TypeDef::Record(y)) => said("field", &fields(p, x), &fields(q, y)),
            (TypeDef::Sum(x), TypeDef::Sum(y)) => {
                let same = variants(self.pairs, old, new);
                let names = |vs: &[Variant]| vs.iter().map(|v| v.name.clone()).collect::<Vec<_>>();
                let mut out = in_words("variant", &names(x), &names(y), &same);
                for (i, j) in same {
                    let inside = said("field", &fields(p, &x[i].fields), &fields(q, &y[j].fields));
                    out.extend(inside.into_iter().map(|what| format!("{what} in `{}`", y[j].name)));
                }
                out
            }
            _ => Vec::new(),
        }
    }
}

pub(super) fn said(what: &str, old: &[Part<'_>], new: &[Part<'_>]) -> Vec<String> {
    let names = |all: &[Part<'_>]| all.iter().map(|x| x.name.to_string()).collect::<Vec<_>>();
    let same = matched(old, new);
    let mut out = in_words(what, &names(old), &names(new), &same);
    out.extend(retyped(what, old, new, &same));
    out
}

/// What has another type among parts of which `same` are the same.
fn retyped(what: &str, old: &[Part<'_>], new: &[Part<'_>], same: &[(usize, usize)]) -> Vec<String> {
    let differ = same.iter().filter(|(i, j)| old[*i].ty != new[*j].ty);
    differ.map(|(i, j)| format!("{what} `{}` is {}, it was {}", new[*j].name, new[*j].ty, old[*i].ty)).collect()
}

/// What is new, gone and renamed among parts, by their names and which of them are the same.
fn in_words(what: &str, old: &[String], new: &[String], same: &[(usize, usize)]) -> Vec<String> {
    let mut out = Vec::new();
    for (i, j) in same.iter().filter(|(i, j)| old[*i] != new[*j]) {
        out.push(format!("{what} `{}` is taken to be `{}` under another name", new[*j], old[*i]));
    }
    let gone = (0..old.len()).filter(|i| !same.iter().any(|(a, _)| a == i));
    out.extend(gone.map(|i| format!("{what} `{}` is gone", old[i])));
    let added = (0..new.len()).filter(|j| !same.iter().any(|(_, b)| b == j));
    out.extend(added.map(|j| format!("{what} `{}` is new", new[j])));
    out
}

/// Which variant of the old sum is which of the new one: by name; then, of what is left, those at one place that hold
/// the same.
fn variants(pairs: &Pairs<'_>, old: TypeId, new: TypeId) -> Vec<(usize, usize)> {
    let [p, q] = pairs.programs;
    let part = |p: &Program, v: &Variant| fields(p, &v.fields).into_iter().map(|f| f.ty + ",").collect::<String>();
    match (&p.ty(old).def, &q.ty(new).def) {
        (TypeDef::Sum(x), TypeDef::Sum(y)) => {
            let x: Vec<Part<'_>> = x.iter().map(|v| Part { name: &v.name, ty: part(p, v) }).collect();
            let y: Vec<Part<'_>> = y.iter().map(|v| Part { name: &v.name, ty: part(q, v) }).collect();
            matched(&x, &y)
        }
        _ => vec![(0, 0)],
    }
}

/// What in a declaration of both is taken to have another name now: what an edit calls it there, `by` or `Held.by`, and
/// that name. The variants first, for a field is one of a variant with its name now.
pub(crate) fn recalled(pairs: &Pairs<'_>, [a, b]: [DeclRef; 2]) -> Vec<(String, String)> {
    let [p, q] = pairs.programs;
    let of = |old: &[Part<'_>], new: &[Part<'_>], outer: &str| -> Vec<(String, String)> {
        let same = matched(old, new).into_iter().map(|(i, j)| (old[i].name, new[j].name));
        same.filter(|(then, now)| then != now).map(|(then, now)| (format!("{outer}{then}"), now.into())).collect()
    };
    let (DeclRef::Type(old), DeclRef::Type(new)) = (a, b) else {
        let (x, y) = (bound_by(p, a), bound_by(q, b));
        return of(&params(p, &x), &params(q, &y), "");
    };
    match (&p.ty(old).def, &q.ty(new).def) {
        (TypeDef::Record(x), TypeDef::Record(y)) => of(&fields(p, x), &fields(q, y), ""),
        (TypeDef::Sum(x), TypeDef::Sum(y)) => {
            let same = variants(pairs, old, new);
            let renamed = same.iter().filter(|(i, j)| x[*i].name != y[*j].name);
            let mut out: Vec<_> = renamed.map(|(i, j)| (x[*i].name.to_string(), y[*j].name.to_string())).collect();
            for (i, j) in same {
                out.extend(of(&fields(p, &x[i].fields), &fields(q, &y[j].fields), &format!("{}.", y[j].name)));
            }
            out
        }
        _ => Vec::new(),
    }
}

/// Every parameter, also the trace of a law.
fn bound_by(p: &Program, d: DeclRef) -> Vec<&Param> {
    match d {
        DeclRef::Law(l) => p.law(l).params.iter().collect(),
        DeclRef::Test(t) => p.test(t).params.iter().collect(),
        d => params_of(p, d).into_iter().flatten().collect(),
    }
}

/// `same` are places here and there; `here` is of the program `from`.
fn parts(
    tag: usize,
    same: &[(usize, usize)],
    here: &[Field],
    there: &[Field],
    its: &mut [Interp<'_>; 2],
    from: Which,
) -> Parts {
    let default = |of: Which, f: &Field| f.default.as_ref().and_then(|e| its[of.i()].fork().eval_closed(e).ok());
    let fields = there.iter().enumerate().map(|(j, f)| match same.iter().find(|(_, b)| *b == j) {
        Some((i, _)) => Comes::Field(*i),
        None => default(from.other(), f).map_or_else(|| Comes::Nowhere(f.name.to_string()), Comes::Default),
    });
    let fields = fields.collect();
    let left = here.iter().enumerate().filter(|(i, _)| !same.iter().any(|(a, _)| a == i));
    let left = left.map(|(i, f)| (i, f.name.to_string(), default(from, f))).collect();
    Parts { tag: u32::try_from(tag).unwrap_or(0), fields, left }
}

/// `v` with `of` each value directly in it, where `v` itself is of no declared type.
fn inside(v: &Value, of: &mut dyn FnMut(&Value) -> Carried<Value>) -> Carried<Value> {
    let mut all = |xs: &[Value]| xs.iter().map(&mut *of).collect::<Carried<Vec<Value>>>();
    Ok(match v {
        Value::List(xs) => Value::List(xs.iter().map(of).collect::<Carried<_>>()?),
        Value::Array(xs) => Value::Array(xs.iter().map(of).collect::<Carried<_>>()?),
        Value::Tuple(xs) => Value::Tuple(Rc::from(all(xs)?)),
        Value::Set(xs) => Value::Set(Rc::new(xs.iter().map(of).collect::<Carried<_>>()?)),
        Value::Map(m) => Value::Map(Rc::new(m.iter().map(|(k, x)| Ok((of(k)?, of(x)?))).collect::<Carried<_>>()?)),
        Value::Group(xs) => {
            Value::Group(Rc::new(xs.iter().map(|(name, x)| Ok((name.clone(), of(x)?))).collect::<Carried<_>>()?))
        }
        Value::Range(r) => Value::Range(Rc::new(RangeValue { lo: of(&r.lo)?, hi: of(&r.hi)?, inclusive: r.inclusive })),
        Value::Func(_) | Value::Event(_) | Value::World(_) | Value::Step(_) | Value::Trace(_) => {
            return Err(Lost("a function, a step or a world is of one program".into()));
        }
        Value::Record(..) | Value::Variant(..) | Value::Failure(_) => {
            return Err(Lost("a value of a type nobody declared".into()));
        }
        Value::Unit
        | Value::Bool(_)
        | Value::Int(_)
        | Value::Word(..)
        | Value::Float(_)
        | Value::Dec(_)
        | Value::Time(_)
        | Value::Qty(..)
        | Value::Id(_)
        | Value::Date(_)
        | Value::Text(_)
        | Value::Url(_)
        | Value::Token(_)
        | Value::Bytes(_)
        | Value::Regex(_) => v.clone(),
    })
}
