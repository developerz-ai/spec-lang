//! Writes to a place: a state or a `var`, or a part of one.

use super::{Encoder, Flow, R, Since, Sv, lost};
use crate::claim::{End, Kind};
use crate::term::{Coll, Terms};
use spec_lang_lir::node::{Expr, Place, PlaceRoot, PlaceStep};
use spec_lang_lir::{LTy, Prim};
use spec_lang_proof::TermId;
use spec_lang_syntax::Span;

/// One step into a place, its key worked out.
#[derive(Clone, Copy, Debug)]
enum Key {
    Field(spec_lang_proof::ConId, u32),
    Map(TermId),
    List(TermId),
}

impl<'l> Encoder<'l> {
    /// `place = value;`
    pub(super) fn assign(&mut self, fl: &mut Flow<'l>, place: &'l Place, value: &'l Expr, span: Span) -> R<()> {
        let v = self.expr(fl, value)?;
        if fl.live == Terms::FALSE {
            return Ok(());
        }
        // A whole `var` may hold a function, of which there is no term.
        if let (PlaceRoot::Local(name), true) = (&place.root, place.path.is_empty() && place.check.is_none()) {
            return self.set_local(fl, name, v, span);
        }
        let v = self.term(&v)?;
        let Some(keys) = self.keys(fl, place)? else { return Ok(()) };
        // An assignment adds the key it ends in; anything else has to be there.
        let needed = keys.len() - usize::from(matches!(keys.last(), Some(Key::Map(_))));
        self.write(fl, place, &keys, needed, v, span)
    }

    /// `place.push(x);` and the like.
    pub(super) fn mutate(
        &mut self,
        fl: &mut Flow<'l>,
        place: &'l Place,
        op: Prim,
        args: &'l [Expr],
        span: Span,
    ) -> R<()> {
        let mut given = Vec::with_capacity(args.len() + 1);
        for a in args {
            given.push(self.expr(fl, a)?);
        }
        let Some(keys) = self.keys(fl, place)? else { return Ok(()) };
        let root = self.root(fl, place, span)?;
        let old = self.read(fl, root, &keys, span, &name_of(self, place))?;
        given.insert(0, Sv::T(old));
        let types: Vec<LTy> = std::iter::once(place.ty.clone()).chain(args.iter().map(|a| a.ty.clone())).collect();
        let new = self.apply_prim(fl, op, given, &types, &place.ty, span)?;
        if fl.live == Terms::FALSE {
            return Ok(());
        }
        let new = self.term(&new)?;
        self.write(fl, place, &keys, 0, new, span)
    }

    fn keys(&mut self, fl: &mut Flow<'l>, place: &'l Place) -> R<Option<Vec<Key>>> {
        let mut out = Vec::with_capacity(place.path.len());
        for step in &place.path {
            out.push(match step {
                PlaceStep::Field { ty, index } => {
                    Key::Field(self.sorts.con(&mut self.terms, &LTy::Named(*ty), 0)?, *index)
                }
                PlaceStep::MapKey(k) => match self.value(fl, k)? {
                    Some(k) => Key::Map(k),
                    None => return Ok(None),
                },
                PlaceStep::ListIndex(k) => match self.value(fl, k)? {
                    Some(k) => Key::List(k),
                    None => return Ok(None),
                },
                PlaceStep::ArrayIndex(k) => return lost(k.span, "a write inside an array"),
            });
        }
        Ok((fl.live != Terms::FALSE).then_some(out))
    }

    fn root(&mut self, fl: &Flow<'l>, place: &Place, span: Span) -> R {
        match &place.root {
            PlaceRoot::State(s) => match fl.world.get(s.index()) {
                Some(&t) => Ok(t),
                None => lost(span, "a state written where there is no world"),
            },
            PlaceRoot::Local(name) => match fl.locals.iter().rev().find(|l| *l.name == **name) {
                Some(l) => self.term(&l.value.clone()),
                None => lost(span, format!("`{name}`, which has no value here")),
            },
        }
    }

    /// The part the keys lead to; the code fails `Missing` where there is none.
    fn read(&mut self, fl: &mut Flow<'l>, root: TermId, keys: &[Key], span: Span, name: &str) -> R {
        let mut at = root;
        for key in keys {
            at = match *key {
                Key::Field(con, index) => self.terms.sel(con, index, at)?,
                Key::Map(k) => {
                    let there = self.terms.has(at, k)?;
                    self.or_fail(fl, there, Kind::Key, span, name)?;
                    self.terms.get(at, k)?
                }
                Key::List(i) => {
                    let there = self.in_bounds(at, i)?;
                    self.or_fail(fl, there, Kind::Key, span, name)?;
                    self.item_at(at, i)?
                }
            };
        }
        Ok(at)
    }

    /// The value with `v` at the keys, where all but the last key are there.
    fn update(&mut self, at: TermId, keys: &[Key], v: TermId) -> R {
        let Some((key, rest)) = keys.split_first() else { return Ok(v) };
        match *key {
            Key::Field(con, index) => {
                let inner = self.terms.sel(con, index, at)?;
                let inner = self.update(inner, rest, v)?;
                let mut fields = Vec::new();
                for i in 0..u32::try_from(self.terms.bank.fields_of(con)?.len()).unwrap_or(0) {
                    fields.push(if i == index { inner } else { self.terms.sel(con, i, at)? });
                }
                Ok(self.terms.con(con, &fields)?)
            }
            Key::Map(k) => {
                let inner = if rest.is_empty() {
                    v
                } else {
                    let old = self.terms.get(at, k)?;
                    self.update(old, rest, v)?
                };
                Ok(self.terms.store(at, k, inner)?)
            }
            Key::List(i) => {
                let old = self.item_at(at, i)?;
                let inner = self.update(old, rest, v)?;
                self.put(at, i, inner)
            }
        }
    }

    /// The list with another item at a place it has.
    fn put(&mut self, list: TermId, at: TermId, x: TermId) -> R {
        if let (Some(items), Some(n)) = (self.items_of(list)?, self.terms.number(at)) {
            let mut out = self.terms.empty(self.terms.bank.sort_of(list)?)?;
            for (i, item) in (0..).zip(items) {
                out = self.terms.push(out, if i == n { x } else { item })?;
            }
            return Ok(out);
        }
        let new = self.terms.coll(Coll::Put, &[list, at, x], self.terms.bank.sort_of(list)?)?;
        let inside = self.in_bounds(list, at)?;
        let there = self.terms.has(new, x)?;
        let there = self.terms.implies(inside, there)?;
        self.fact(there, Since::Always);
        self.each_of(new, |s, y| {
            let either = [s.terms.eq(y, x)?, s.terms.has(list, y)?];
            Ok(s.terms.or(&either)?)
        })?;
        self.where_there(inside, new, list)
    }

    /// Checks, then stores: the value, its key, that the first `needed` keys lead somewhere, and each claim of what stands
    /// around the place.
    fn write(
        &mut self,
        fl: &mut Flow<'l>,
        place: &'l Place,
        keys: &[Key],
        needed: usize,
        v: TermId,
        span: Span,
    ) -> R<()> {
        if matches!(place.root, PlaceRoot::State(_)) && !self.lir.flows.is_empty() {
            return lost(span, "a write that a `flow` may forbid");
        }
        let name = name_of(self, place);
        let of = match &place.root {
            PlaceRoot::State(s) => self.lir.state(*s).info.qualified.clone(),
            PlaceRoot::Local(n) => n.clone(),
        };
        let broken =
            |more: &str| End::Stop { code: "E-CLAIM", span, says: format!("a write to {of} breaks its type: {more}") };
        if let Some(t) = &place.check {
            self.owed(fl, v, t, span, broken(""), &name)?;
        }
        if let (Some(t), Some(Key::Map(k))) = (&place.key, keys.last()) {
            self.owed(fl, *k, t, span, broken("the key: "), &format!("{name}:key"))?;
        }
        let root = self.root(fl, place, span)?;
        self.read(fl, root, &keys[..needed], span, &name)?;
        if fl.live == Terms::FALSE {
            return Ok(());
        }
        let new = self.update(root, keys, v)?;
        for (depth, claim) in &place.around {
            let mut part = new;
            for key in &keys[..*depth as usize] {
                part = match *key {
                    Key::Field(con, index) => self.terms.sel(con, index, part)?,
                    Key::Map(k) => self.terms.get(part, k)?,
                    Key::List(i) => self.item_at(part, i)?,
                };
            }
            let holds = self.meets(part, *claim)?;
            self.claim(fl, holds, Kind::Type, span, broken(""), &format!("{name}:around"))?;
        }
        match &place.root {
            PlaceRoot::State(s) => {
                fl.world[s.index()] = new;
                Ok(())
            }
            PlaceRoot::Local(n) => self.set_local(fl, n, Sv::T(new), span),
        }
    }

    pub(super) fn set_local(&mut self, fl: &mut Flow<'l>, name: &str, v: Sv<'l>, span: Span) -> R<()> {
        match fl.locals.iter_mut().rev().find(|l| *l.name == *name) {
            Some(l) => {
                l.value = v;
                Ok(())
            }
            None => lost(span, format!("`{name}`, which has no value here")),
        }
    }
}

/// `tasks[].title`.
fn name_of(s: &Encoder<'_>, place: &Place) -> String {
    let mut out = match &place.root {
        PlaceRoot::State(id) => s.lir.state(*id).info.name.clone(),
        PlaceRoot::Local(n) => n.clone(),
    };
    for step in &place.path {
        match step {
            PlaceStep::Field { ty, index } => {
                let name = match &s.lir.ty(*ty).def {
                    spec_lang_lir::TypeDef::Record { fields } => fields.get(*index as usize).map(|f| f.name.as_str()),
                    _ => None,
                };
                out += &format!(".{}", name.unwrap_or("?"));
            }
            PlaceStep::MapKey(_) | PlaceStep::ListIndex(_) | PlaceStep::ArrayIndex(_) => out += "[]",
        }
    }
    out
}
