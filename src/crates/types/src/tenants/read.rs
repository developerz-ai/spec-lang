//! What stands in a place when it is read: whose it is, and what it is called.

use super::body::Walk;
use super::flow::{Flow, Val, Whose, Why};
use super::term::{Fact, Facts, Term};
use super::{Group, Holds};
use crate::ty::erase;
use spec_lang_ir::{DeclRef, Name, StateId, Subject, TypeDef, TypeId};
use spec_lang_syntax::Span;
use std::rc::Rc;

impl<'p> Walk<'_, 'p> {
    /// `flow` by the names that are known here.
    pub(super) fn settled(&self, flow: Flow) -> Flow {
        let facts = &self.stand.facts;
        flow.each(|_, whose| Some(if let Whose::One(t) = &whose { facts.whose(t) } else { whose }))
    }

    /// `flow` where what `facts` say will no longer be known: what is seen to be the caller's stays that.
    pub(super) fn leaving(&self, facts: &Facts, flow: Flow) -> Flow {
        flow.each(|group, whose| {
            let Whose::One(t) = &whose else { return Some(whose) };
            let set = facts.sets_with(t).into_iter().find(|s| self.is_theirs(group, &Whose::In(s.clone()), facts));
            Some(set.map_or_else(|| facts.whose(t), Whose::In))
        })
    }

    pub(super) fn fields_of(&self, ty: TypeId) -> Vec<&'p Name> {
        match &self.pass.p.ty(ty).def {
            TypeDef::Record(fields) => fields.iter().map(|f| &f.name).collect(),
            _ => Vec::new(),
        }
    }

    /// `v` by the names that are known here.
    pub(super) fn named(&self, mut v: Val) -> Val {
        v.flow = self.settled(v.flow);
        if let Some(rows) = &mut v.apart
            && let Whose::One(t) = &rows.whose
        {
            rows.whose = self.stand.facts.whose(t);
        }
        v
    }

    pub(super) fn stepped(&mut self, mut v: Val, at: Span, how: &str) -> Val {
        v.flow = v.flow.step(&mut self.pass.steps, at, || how.to_string());
        if let Some(rows) = &mut v.apart {
            rows.why.path = Some(self.pass.steps.add(rows.why.path, at, || how.to_string()));
        }
        v
    }

    pub(super) fn local(&self, name: &str) -> Val {
        self.stand.env.iter().rev().find(|(n, _)| *n == name).map_or_else(Val::default, |(_, v)| v.clone())
    }

    /// The field `i` of `v`, a `ty`.
    pub(super) fn field(&self, v: &Val, ty: TypeId, i: u32) -> Option<Term> {
        if let Some(known) = v.fields.get(&i) {
            return Some(known.clone());
        }
        let of = v.term.as_ref()?;
        let at = if of.is_of_a_place() { self.stand.log.field_at(ty, i, v.at) } else { 0 };
        Some(Term::Field(Rc::new(of.clone()), ty, i, at))
    }

    /// Whose the row `v` is, a `ty`.
    pub(super) fn tenant(&self, v: &Val, ty: TypeId) -> Option<(Group, Option<Term>)> {
        let (group, i) = *self.pass.of.get(&ty)?;
        Some((group, self.field(v, ty, i)))
    }

    /// The row `v` of a place, a `ty`: it is made of the rows of whoever it is of.
    fn row(&mut self, v: &Val, ty: TypeId, at: Span) -> Flow {
        let Some((group, whose)) = self.tenant(v, ty) else { return Flow::default() };
        let name = self.pass.p.snippet(at).to_string();
        let whose = whose.map_or(Whose::Any, |t| self.stand.facts.whose(&t));
        let path = self.pass.steps.add(None, at, || format!("`{name}` is a row of `{}`", self.pass.p.ty(ty).info.name));
        Flow::of(group, whose, Why { ty, path: Some(path), mend: None })
    }

    /// Rows of anybody, of each of `groups`.
    fn anybodys(&mut self, groups: impl IntoIterator<Item = Group>, at: Span) -> Flow {
        let p = self.pass.p;
        let mut out = Flow::default();
        for g in groups {
            let ty = self.pass.groups[g].ty;
            let of = &p.ty(ty).info.name;
            let how = || format!("`{}` may have rows of any `{of}` in it", p.snippet(at));
            let path = self.pass.steps.add(None, at, how);
            out.add(Flow::of(g, Whose::Any, Why { ty, path: Some(path), mend: None }));
        }
        out
    }

    /// Rows of anybody, of all that can stand in `s`.
    pub(super) fn anybodys_in(&mut self, s: StateId, at: Span) -> Flow {
        let ty = erase(self.pass.p, &self.pass.p.state(s).ty, &[]);
        self.anybodys(self.pass.groups_in(&ty), at)
    }

    /// What stands in `s` under `key`, read at `at`.
    pub(super) fn entry(&mut self, s: StateId, key: &Val, at: Span) -> Val {
        self.known.reads.insert(s);
        let now = self.now();
        let term = key.term.clone().map(|k| Term::Row(s, self.stand.log.entries_at(s, now), Rc::new(k)));
        let mut v = Val { term, at: now, ..Val::default() };
        v.flow = match self.pass.states[s.index()].clone() {
            Holds::Rows(ty) => self.row(&v, ty, at),
            Holds::Row(ty) => self.anybodys(self.pass.of.get(&ty).map(|(g, _)| *g), at),
            Holds::Among(groups) => self.anybodys(groups, at),
        };
        v.flow.add(key.all());
        let asked = self.asked_of(s, &v);
        v.with(asked)
    }

    /// What it hangs on beside the row `v` of `s` whether the caller may do something with it.
    pub(super) fn asked_of(&mut self, s: StateId, v: &Val) -> Flow {
        let subjects: Vec<Subject> = super::subjects(self.pass.p, s).collect();
        if subjects.is_empty() {
            return Flow::default();
        }
        let (own, mut out) = (v.all(), Flow::default());
        for subject in subjects {
            let args = [Val::default(), v.clone()].into_iter().take(1 + usize::from(subject.takes_row));
            let at = self.pass.p.state(s).info.name_span;
            let (says, failed) = self.handled(|w| w.run_of(DeclRef::Fn(subject.f), args.map(Some).collect(), at));
            out.add(says.all().join(failed));
        }
        out.each(|group, whose| own.rows().all(|(g, w, _)| (g, w) != (group, &whose)).then_some(whose))
    }

    /// The keys of `s`, as a set.
    pub(super) fn those_in(&self, s: StateId) -> Term {
        Term::Whole(s, self.stand.log.taken_at(s, self.now()))
    }

    /// Whether `s` is known to have an entry under `key`.
    pub(super) fn is_there(&self, s: StateId, key: &Val) -> bool {
        key.term.as_ref().is_some_and(|k| self.stand.facts.is_within(k, &self.those_in(s)))
    }

    /// It goes on only where `s` has an entry under `key`, which `flow` decides.
    pub(super) fn has_to_be_there(&mut self, s: StateId, key: &Val, flow: Flow, at: Span) {
        if self.is_there(s, key) {
            return;
        }
        self.halt(flow, at, "whether it is there");
        if let Some(key) = &key.term {
            self.stand.facts.learn(&Fact::Within(key.clone(), self.those_in(s)));
        }
    }

    pub(super) fn state(&mut self, s: StateId, at: Span) -> Val {
        self.known.reads.insert(s);
        let now = self.now();
        match self.pass.states[s.index()].clone() {
            Holds::Rows(ty) => self.rows(s, ty, at),
            Holds::Row(ty) => {
                let term = Some(Term::Whole(s, self.stand.log.entries_at(s, now)));
                let mut v = Val { term, at: now, ..Val::default() };
                v.flow = self.row(&v, ty, at);
                v
            }
            Holds::Among(groups) => {
                let term = Some(Term::Whole(s, self.stand.log.entries_at(s, now)));
                let flow = self.anybodys(groups, at);
                Val { term, at: now, flow, ..Val::default() }
            }
        }
    }
}

impl Val {
    /// The parameter at `i`, whatever the caller gives for it.
    pub(super) fn param(i: usize) -> Val {
        Val { term: Some(Term::Param(u32::try_from(i).unwrap_or(u32::MAX))), ..Val::of(Flow::param(i)) }
    }
}
