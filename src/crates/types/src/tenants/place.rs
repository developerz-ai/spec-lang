//! Writes, and what else takes a value away from who may have it.

use super::Holds;
use super::body::Walk;
use super::branch::Writes;
use super::flow::{Flow, Val, Whose, Why};
use super::held::Change;
use super::term::{Fact, Term};
use super::{Group, caller::Theirs};
use spec_lang_ir::{FlowDecl, MutOp, Place, PlaceRoot, PlaceStep, StateId, TypeId};
use spec_lang_syntax::Span;
use std::collections::BTreeSet;

/// Where a value goes.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Sink {
    /// Into a row of this one's; `None` where nobody can say whose it is.
    Tenant(Group, Option<Term>),
    /// To a place that has rows of anybody of these in it: whoever reads it knows that it may be of any.
    Place(BTreeSet<Group>),
}

impl Sink {
    /// To a place that says of nobody that it is theirs.
    pub(super) fn nobodys() -> Sink {
        Sink::Place(BTreeSet::new())
    }
}

/// A place that a declaration puts something in which its caller gives.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Need {
    at: (u32, u32, u32),
    pub(super) sink: Sink,
    /// What the place is called.
    pub(super) what: String,
}

impl<'p> Walk<'_, 'p> {
    /// `flow` goes to `sink`, which is called `what`.
    pub(super) fn put(&mut self, flow: Flow, sink: &Sink, at: Span, what: &str) {
        let flow = self.settled(flow);
        let wrong = flow.clone().rows_only().each(|group, whose| {
            let fits = match sink {
                Sink::Tenant(of, Some(t)) => {
                    *of == group && matches!(&whose, Whose::One(w) if self.stand.facts.are_same(w, t))
                }
                Sink::Tenant(_, None) => false,
                Sink::Place(of) => of.contains(&group),
            };
            (!fits).then_some(whose)
        });
        if self.pass.last && !wrong.is_empty() {
            self.misplaced(&wrong, sink, at, what);
        }
        if flow.has_params() {
            let said = |t: &Term| Some(self.stand.facts.name(t)).filter(|t| !t.is_since(1));
            let sink = match sink {
                Sink::Tenant(group, whose) => Sink::Tenant(*group, whose.as_ref().and_then(said)),
                place => place.clone(),
            };
            let need = Need { at: (at.file.0, at.lo, at.hi), sink, what: what.to_string() };
            self.known.needs.entry(need).or_default().add(flow.params_only());
        }
    }

    /// `v` is assigned to `place`, or with `whole` false left in it by whoever it was lent to.
    pub(super) fn write(&mut self, place: &'p Place, v: Val, at: Span, whole: bool) {
        self.keeps(place, &Change::To(&v));
        self.store(place, v, at, whole);
    }

    fn store(&mut self, place: &'p Place, v: Val, at: Span, whole: bool) {
        let s = match &place.root {
            PlaceRoot::State(s) => *s,
            PlaceRoot::Local { name, .. } => {
                let keys = self.keys(place);
                let flow = self.settled(v.all().join(keys).join(self.total()));
                let is_all = whole && place.path.is_empty();
                self.put_local(name, if is_all { v } else { Val::default() }, flow, is_all);
                return;
            }
            PlaceRoot::Device(_) => {
                let flow = v.all().join(self.total());
                return self.put(flow, &Sink::nobodys(), at, "a register");
            }
        };
        let name = format!("the state `{}`", self.pass.p.state(s).info.name);
        let (ty, key, rest) = match (self.pass.states[s.index()].clone(), place.path.as_slice()) {
            (Holds::Rows(ty), [PlaceStep::Index(key), rest @ ..]) => (ty, Some(self.expr(key)), rest),
            (Holds::Row(ty), rest) => (ty, None, rest),
            (holds, _) => {
                let flow = v.all().join(self.keys(place)).join(self.total());
                let of = if let Holds::Among(of) = holds { of } else { BTreeSet::new() };
                self.put(flow, &Sink::Place(of), at, &name);
                self.no_longer_keyed(s);
                self.changed(s, place);
                return;
            }
        };
        let old = self.at_place(s, key.as_ref(), place.span);
        let p = self.pass.p;
        let fields = self.pass.typed.fields(place).to_vec();
        let is_moved =
            |f: &FlowDecl| if rest.is_empty() { f.record == ty } else { fields.contains(&(f.record, f.field)) };
        // A row that is new moves nothing.
        let is_new = rest.is_empty() && key.as_ref().is_some_and(|k| self.is_unused(s, k));
        if !is_new && p.flows.iter().any(is_moved) {
            // Which moves are legal hangs on where it is.
            self.halt(old.all(), place.span, "whether it may move");
        }
        let keys = key.as_ref().map(Val::all).unwrap_or_default();
        if rest.is_empty() {
            let Some((group, whose)) = self.tenant(&v, ty) else { return };
            let flow = v.all().join(keys).join(self.total());
            self.put(flow, &Sink::Tenant(group, whose.clone()), at, &format!("a row of {name}"));
            self.stands_under_its_id(s, &v, key.as_ref(), whole);
            self.changed(s, place);
            // What stands there now is known.
            let now = self.at_place(s, key.as_ref(), place.span);
            if let (Some((_, Some(now))), Some(whose)) = (self.tenant(&now, ty), whose) {
                self.stand.facts.learn(&Fact::Same(now, whose));
            }
            if let Some(key) = key.and_then(|k| k.term) {
                self.stand.facts.learn(&Fact::Within(key, self.those_in(s)));
            }
            return;
        }
        if let Some(key) = &key {
            self.has_to_be_there(s, key, old.all(), place.span);
        }
        let more = rest.iter().filter_map(|step| if let PlaceStep::Index(k) = step { Some(k) } else { None });
        let flow = v.all().join(keys).join(self.all(more)).join(self.total());
        let Some((group, whose)) = self.tenant(&old, ty) else { return };
        let (_, x) = self.pass.of[&ty];
        if fields.first() == Some(&(ty, x)) {
            // It is somebody else's from here on, with all that is in it.
            let now = if rest.len() == 1 && whole { v.term.clone() } else { None };
            let all = whose.map_or(Whose::Any, Whose::One);
            let path = self.pass.steps.add(None, place.span, || format!("the row in {name} becomes somebody else's"));
            let all = Flow::of(group, all, Why { ty, path: Some(path), mend: None });
            let what = format!("a row of {name}, which it makes somebody else's");
            self.put(flow.join(all), &Sink::Tenant(group, now.clone()), at, &what);
            self.changed(s, place);
            let new = self.at_place(s, key.as_ref(), place.span);
            if let (Some((_, Some(new))), Some(now)) = (self.tenant(&new, ty), now) {
                self.stand.facts.learn(&Fact::Same(new, now));
            }
            return;
        }
        self.put(flow, &Sink::Tenant(group, whose), at, &format!("a row of {name}"));
        if self.pass.keyed.get(&s).is_some_and(|id| fields.first() == Some(&(ty, *id))) {
            self.no_longer_keyed(s);
        }
        self.changed(s, place);
    }

    /// Whether nothing stands in `s` under `key`, an id that was made since the last write to it.
    fn is_unused(&self, s: StateId, key: &Val) -> bool {
        let Some(Term::Local(name)) = &key.term else { return false };
        self.unused.contains(name) && self.stand.log.entries_at(s, self.now()) < *name
    }

    /// A member that changes `place`: `push`, `insert` or `remove`, with `args`.
    pub(super) fn mutate(&mut self, place: &'p Place, op: MutOp, args: &[Val], at: Span) {
        self.keeps(place, &Change::By(op, args));
        let flow = args.iter().fold(Flow::default(), |out, v| out.join(v.all()));
        let one = match (&place.root, op, args) {
            (PlaceRoot::State(s), MutOp::Remove, [key]) if place.path.is_empty() => Some((*s, key)),
            _ => None,
        };
        let rows = one.and_then(|(s, key)| match self.pass.states[s.index()] {
            Holds::Rows(ty) => Some((s, key, ty)),
            _ => None,
        });
        let Some((s, key, ty)) = rows else {
            return self.store(place, Val::of(flow), at, false);
        };
        let old = self.at_place(s, Some(key), at);
        let Some((group, whose)) = self.tenant(&old, ty) else { return };
        let flow = flow.join(self.asked_of(s, &old));
        let what = format!("a row of the state `{}`", self.pass.p.state(s).info.name);
        self.put(flow.join(self.total()), &Sink::Tenant(group, whose), at, &what);
        self.write_down(&Writes { taken: BTreeSet::from([s]), ..Writes::default() });
    }

    /// The row in `s`: the one under `key`, or the one that the state is.
    fn at_place(&mut self, s: StateId, key: Option<&Val>, at: Span) -> Val {
        match key {
            Some(key) => self.entry(s, key, at),
            None => {
                let now = self.now();
                let term = Some(Term::Whole(s, self.stand.log.entries_at(s, now)));
                Val { term, at: now, ..Val::default() }
            }
        }
    }

    pub(super) fn keys(&mut self, place: &'p Place) -> Flow {
        let keys = place.path.iter().filter_map(|step| if let PlaceStep::Index(k) = step { Some(k) } else { None });
        self.all(keys)
    }

    /// `place`, in `s`, is written now.
    fn changed(&mut self, s: StateId, place: &Place) {
        let fields: BTreeSet<(TypeId, u32)> = self.pass.typed.fields(place).iter().copied().collect();
        let mut writes = Writes::default();
        // An item of a list, or an entry of a `Map` that has no record in it, is no field of anything.
        if fields.is_empty() {
            writes.entries.insert(s);
        }
        writes.fields = fields;
        self.write_down(&writes);
    }

    /// Whether the row `v` is put under the key that its `id` is.
    fn stands_under_its_id(&mut self, s: StateId, v: &Val, key: Option<&Val>, whole: bool) {
        let Some(id) = self.pass.keyed.get(&s).copied() else { return };
        let Holds::Rows(ty) = self.pass.states[s.index()] else { return };
        let id = self.field(v, ty, id).filter(|_| whole);
        let key = key.and_then(|k| k.term.clone());
        if id.zip(key).is_none_or(|(id, key)| !self.stand.facts.are_same(&id, &key)) {
            self.no_longer_keyed(s);
        }
    }

    fn no_longer_keyed(&mut self, s: StateId) {
        self.pass.changed |= self.pass.keyed.remove(&s).is_some();
    }

    fn put_local(&mut self, name: &str, v: Val, flow: Flow, whole: bool) {
        let fresh = Term::Local(self.fresh());
        let Some((_, known)) = self.stand.env.iter_mut().rev().find(|(n, _)| *n == name) else { return };
        *known = if whole {
            Val { term: v.term.clone().or(Some(fresh)), apart: None, ..v }.with(flow)
        } else {
            // It is changed in some part, so what was known of the whole is not known now.
            Val { term: Some(fresh), ..Val::of(known.all().join(flow)) }
        };
    }

    pub(super) fn read_place(&mut self, place: &'p Place) -> Val {
        let fields = self.pass.typed.fields(place).to_vec();
        let mut fields = fields.into_iter();
        let mut path = place.path.iter();
        let mut v = match &place.root {
            PlaceRoot::State(s) => match path.as_slice() {
                [PlaceStep::Index(key), ..] => {
                    path.next();
                    let key = self.expr(key);
                    self.entry(*s, &key, place.span)
                }
                _ => self.state(*s, place.span),
            },
            PlaceRoot::Local { name, .. } => self.local(name),
            PlaceRoot::Device(_) => Val::default(),
        };
        for step in path {
            v = match (step, fields.next()) {
                (PlaceStep::Field(_), Some((ty, i))) => {
                    Val { term: self.field(&v, ty, i), at: v.at, ..Val::of(v.all()) }
                }
                (PlaceStep::Index(k), _) => Val::of(v.all().join(self.expr(k).all())),
                (PlaceStep::Field(_), None) => Val::of(v.all()),
            };
        }
        v
    }

    // ---- the caller ----

    /// Whether rows of `whose` are for whoever this declaration answers.
    pub(super) fn is_theirs(&self, group: Group, whose: &Whose, facts: &super::term::Facts) -> bool {
        match (self.pass.answers.get(&self.decl).and_then(|a| a.theirs(group)), whose) {
            (Some(Theirs::One(by)), Whose::One(t)) => facts.are_same(t, by),
            (Some(Theirs::In(set)), Whose::One(t)) => facts.is_within(t, set),
            (Some(Theirs::In(set)), Whose::In(of)) => facts.are_same(of, set),
            _ => false,
        }
    }

    /// `flow` without the rows that the caller has anyway.
    pub(super) fn beyond_the_caller(&self, flow: Flow) -> Flow {
        flow.each(|group, whose| (!self.is_theirs(group, &whose, &self.stand.facts)).then_some(whose))
    }

    /// Whoever called is told `flow`, which is called `what`.
    pub(super) fn tell(&mut self, flow: &Flow, at: Span, what: &str) {
        if !self.pass.last || !self.pass.answers.get(&self.decl).is_some_and(|a| a.is_somebody()) {
            return;
        }
        let wrong = self.beyond_the_caller(flow.clone().rows_only());
        if !wrong.is_empty() {
            self.leaked(&wrong, at, what);
        }
    }
}
