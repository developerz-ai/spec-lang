//! What a type asks of a value beside its shape: a range, a size, a claim. A value that is none of its type stops the run, and
//! whoever called learns that it did.

use super::Holds;
use super::body::Walk;
use super::caller::said;
use super::flow::{Flow, Items, Val};
use super::term::Term;
use crate::ty::Type;
use spec_lang_ir::{
    MutOp, Place, PlaceRoot, PlaceStep, Program, StateId, Ty, TyArg, TypeDef, TypeId, is_refined, open, within,
};
use spec_lang_syntax::Span;
use std::borrow::Cow;

/// What a write does to its place.
pub(super) enum Change<'v> {
    To(&'v Val),
    By(MutOp, &'v [Val]),
}

impl<'p> Walk<'_, 'p> {
    /// `v` goes where only a `ty` may be.
    pub(super) fn enters(&mut self, v: &Val, ty: &Ty, at: Span) {
        if self.may_be_none(v, ty) {
            let what = format!("whether it is a `{}`", said(self.pass.p, ty));
            self.stop(v.all(), at, &what);
        }
    }

    /// Whether `v` was never held to `ty`. What held once holds: no claim reads a state.
    pub(super) fn may_be_none(&self, v: &Val, ty: &Ty) -> bool {
        let known = || v.term.as_ref().and_then(|t| self.declared(t));
        is_refined(self.pass.p, ty) && known().is_none_or(|known| *known != *ty)
    }

    /// The declared type of the place that `t` was read from.
    fn declared(&self, t: &Term) -> Option<Cow<'p, Ty>> {
        let p = self.pass.p;
        match t {
            Term::Param(i) => self.params().get(*i as usize).map(|x| Cow::Borrowed(&x.ty)),
            Term::Const(c) => p.constant(*c).ty.as_ref().map(Cow::Borrowed),
            Term::Local(n) => self.kinds.get(n).cloned(),
            Term::Field(_, ty, i, _) if p.ty(*ty).generics.is_empty() => field(p, *ty, *i).map(Cow::Borrowed),
            Term::Row(s, ..) => within(&open(p, &p.state(*s).ty).0, Ty::item),
            Term::Call(f, ..) if p.func(*f).generics.is_empty() => p.func(*f).result.as_ref().map(Cow::Borrowed),
            Term::Field(..) | Term::Call(..) | Term::Whole(..) | Term::Item => None,
        }
    }

    /// The declared type of each item of `v`.
    pub(super) fn kind_of_items(&self, v: &Val) -> Option<Cow<'p, Ty>> {
        let p = self.pass.p;
        match &v.each {
            Some(each) if each.items == Items::Keys => {
                let (s, ..) = each.from?;
                within(&open(p, &p.state(s).ty).0, Ty::key)
            }
            Some(_) => None,
            None => within(&open(p, self.declared(v.term.as_ref()?)?).0, item),
        }
    }

    /// `name` is a `ty`, wherever it is written to.
    pub(super) fn is_a_map(&mut self, name: &'p str, ty: Option<&Type>) {
        if let Some(Type::Map(..)) = ty {
            self.maps.insert(name);
        } else {
            self.maps.remove(name);
        }
    }

    /// A write goes on where every step to its place is there, and every type on the way still holds.
    pub(super) fn keeps(&mut self, place: &'p Place, change: &Change<'_>) {
        let mut way = self.way(place);
        let ty = way.ty.take();
        let given = match change {
            Change::To(v) => {
                if let Some(ty) = &ty {
                    self.enters(v, ty, place.span);
                }
                v.all()
            }
            Change::By(op, args) => {
                let depth = place.path.len();
                let inner = ty.map(|t| way.open(self.pass.p, t, depth));
                way.is_lost |= match op {
                    MutOp::Push => false,
                    // Into a list, by a place in it: a set takes one argument.
                    MutOp::Insert => args.len() > 1,
                    MutOp::Remove => {
                        !matches!(inner.as_deref(), Some(Ty::Set(_))) && !self.is_map(place, inner.as_deref(), depth)
                    }
                };
                let item = inner.and_then(|t| within(&t, item));
                if let (MutOp::Push | MutOp::Insert, Some(v), Some(ty)) = (op, args.last(), item) {
                    self.enters(v, &ty, place.span);
                }
                args.iter().fold(Flow::default(), |out, v| out.join(v.all()))
            }
        };
        if self.asks.iter().any(|a| a.at == place.span && a.through.is_none()) {
            let named = way.keys.clone().join(given.clone());
            self.stop(named, place.span, "whether its `@uses` names the entry");
        }
        if !way.is_lost && !way.is_claimed && !way.is_part_claimed {
            return;
        }
        let around = self.around(place, &way).join(way.keys);
        if way.is_lost {
            // What is taken out or put between is found by what is given.
            let by = if let Change::By(..) = change { given.clone() } else { Flow::default() };
            let by = around.clone().join(by);
            if way.is_in_array {
                self.stop(by.clone(), place.span, "whether it is there");
            }
            self.halt(by, place.span, "whether it is there");
        }
        if way.is_claimed || way.is_part_claimed {
            self.stop(around.join(given), place.span, "whether what it is in keeps its type");
        }
    }

    fn way(&mut self, place: &'p Place) -> Way<'p> {
        let p = self.pass.p;
        let mut fields = self.pass.typed.fields(place).to_vec().into_iter();
        let mut way = Way::default();
        let mut ty = match &place.root {
            PlaceRoot::State(s) => Some(Cow::Borrowed(&p.state(*s).ty)),
            PlaceRoot::Local { ty, .. } => ty.as_ref().map(Cow::Borrowed),
            PlaceRoot::Device(_) => None,
        };
        for (depth, step) in place.path.iter().enumerate() {
            let inner = ty.take().map(|t| way.open(p, t, depth));
            ty = match step {
                PlaceStep::Field(_) => fields.next().and_then(|(of, i)| {
                    let args: &[TyArg] = if let Some(Ty::Named(_, args)) = inner.as_deref() { args } else { &[] };
                    field(p, of, i).map(|ty| ty.subst(args))
                }),
                PlaceStep::Index(k) => {
                    let key = self.expr(k);
                    way.keys.add(key.all());
                    let may_be_new = depth + 1 == place.path.len() && self.is_map(place, inner.as_deref(), depth);
                    if may_be_new && let Some(ty) = inner.as_ref().and_then(|t| within(t, Ty::key)) {
                        self.enters(&key, &ty, k.span);
                    }
                    // Whether there is a row is asked for where it is written.
                    way.is_lost |= !may_be_new && !(depth == 0 && self.has_rows(place).is_some());
                    way.is_in_array |= !matches!(inner.as_deref(), Some(Ty::List(_) | Ty::Map(..)));
                    way.first.get_or_insert(key);
                    inner.and_then(|t| within(&t, Ty::item))
                }
            };
        }
        way.ty = ty;
        way
    }

    /// What decides whether a step of `way` is there and what the place is in holds: the row, or all of the root.
    fn around(&mut self, place: &'p Place, way: &Way<'p>) -> Flow {
        match (&place.root, self.has_rows(place), &way.first) {
            (_, Some(s), Some(key)) if !way.is_claimed => self.entry(s, key, place.span).all(),
            (PlaceRoot::State(s), ..) => self.anybodys_in(*s, place.span),
            (PlaceRoot::Local { name, .. }, ..) => self.local(name).all(),
            (PlaceRoot::Device(_), ..) => Flow::default(),
        }
    }

    /// The state that `place` is in, where that is one of rows.
    fn has_rows(&self, place: &Place) -> Option<StateId> {
        match &place.root {
            PlaceRoot::State(s) if matches!(self.pass.states[s.index()], Holds::Rows(_)) => Some(*s),
            _ => None,
        }
    }

    /// Whether what `place` comes to after `depth` steps, a `ty` where one is written, is a `Map`.
    fn is_map(&self, place: &Place, ty: Option<&Ty>, depth: usize) -> bool {
        match (ty, &place.root) {
            (Some(ty), _) => matches!(ty, Ty::Map(..)),
            (None, PlaceRoot::Local { name, .. }) => depth == 0 && self.maps.contains(name.as_str()),
            (None, _) => false,
        }
    }
}

/// The steps from a root to a place that is written.
#[derive(Default)]
struct Way<'p> {
    /// The declared type of the place.
    ty: Option<Cow<'p, Ty>>,
    keys: Flow,
    first: Option<Val>,
    /// A step may lead nowhere, which is a failure in a list or a `Map` and a mistake in an array.
    is_lost: bool,
    is_in_array: bool,
    /// There is a claim on all of the root, and on a part of it.
    is_claimed: bool,
    is_part_claimed: bool,
}

impl<'p> Way<'p> {
    /// `ty`, `depth` steps from the root, without its claims, which are asked again where a part of it is written.
    fn open(&mut self, p: &'p Program, ty: Cow<'p, Ty>, depth: usize) -> Cow<'p, Ty> {
        let (inner, claims) = open(p, ty);
        *(if depth == 0 { &mut self.is_claimed } else { &mut self.is_part_claimed }) |= !claims.is_empty();
        inner
    }
}

/// The type of what is in a list or a set.
fn item(ty: &Ty) -> Option<&Ty> {
    if let Ty::List(t) | Ty::Set(t) = ty { Some(t) } else { None }
}

/// The declared type of the field `i` of a record.
pub(super) fn field(p: &Program, ty: TypeId, i: u32) -> Option<&Ty> {
    match &p.ty(ty).def {
        TypeDef::Record(fields) => fields.get(i as usize).map(|f| &f.ty),
        TypeDef::Sum(_) | TypeDef::Alias(_) | TypeDef::Rules(_) => None,
    }
}
