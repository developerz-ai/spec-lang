//! What a body knows where it stands, and what is left of it where two ways come together and where a loop begins again.

use super::body::Walk;
use super::flow::{Apart, Each, Flow, Truths, Val};
use super::term::{Fact, Facts, Moment, Term};
use spec_lang_ir::{StateId, TypeId};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// One of several ways on, and the value it comes to if it has one.
pub(super) type Way<'w, W> = Box<dyn FnOnce(&mut W) -> Option<Val> + 'w>;

/// What a declaration writes, by itself or through what it calls.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Writes {
    /// Anything: others run between the steps of a task.
    pub(super) all: bool,
    /// The states in which an entry is put, or replaced as a whole.
    pub(super) entries: BTreeSet<StateId>,
    /// Those of which one is taken away: the others stay as they are.
    pub(super) taken: BTreeSet<StateId>,
    pub(super) fields: BTreeSet<(TypeId, u32)>,
}

impl Writes {
    pub(super) fn add(&mut self, more: &Writes) {
        self.all |= more.all;
        self.entries.extend(&more.entries);
        self.taken.extend(&more.taken);
        self.fields.extend(&more.fields);
    }

    pub(super) fn is_none(&self) -> bool {
        *self == Writes::default()
    }
}

/// When each place was written to in this body, in ascending order.
#[derive(Clone, Debug, Default)]
pub(super) struct Log {
    all: Vec<Moment>,
    entries: BTreeMap<StateId, Vec<Moment>>,
    taken: BTreeMap<StateId, Vec<Moment>>,
    fields: BTreeMap<(TypeId, u32), Vec<Moment>>,
}

impl Log {
    fn last(&self, of: Option<&Vec<Moment>>, until: Moment) -> Moment {
        let last = |all: &Vec<Moment>| all.iter().rev().find(|m| **m <= until).copied().unwrap_or(0);
        of.map_or(0, last).max(last(&self.all))
    }

    /// The last write to the entries of `s` that whoever read it at `until` saw.
    pub(super) fn entries_at(&self, s: StateId, until: Moment) -> Moment {
        self.last(self.entries.get(&s), until)
    }

    /// The last write since which an entry that was there may be gone.
    pub(super) fn taken_at(&self, s: StateId, until: Moment) -> Moment {
        self.last(self.taken.get(&s), until).max(self.entries_at(s, until))
    }

    pub(super) fn field_at(&self, ty: TypeId, i: u32, until: Moment) -> Moment {
        self.last(self.fields.get(&(ty, i)), until)
    }

    /// The last write to any of `states`, which have records of `types` in them.
    pub(super) fn last_to(&self, states: &BTreeSet<StateId>, types: &BTreeSet<TypeId>) -> Moment {
        let entries = [&self.entries, &self.taken].into_iter().flatten().filter(|(s, _)| states.contains(s));
        let fields = self.fields.iter().filter(|((ty, _), _)| types.contains(ty));
        let each = entries.map(|(_, all)| all).chain(fields.map(|(_, all)| all)).chain([&self.all]);
        each.filter_map(|all| all.last()).copied().max().unwrap_or(0)
    }

    pub(super) fn write(&mut self, what: &Writes, at: Moment) {
        if what.all {
            self.all.push(at);
        }
        what.entries.iter().for_each(|s| self.entries.entry(*s).or_default().push(at));
        what.taken.iter().for_each(|s| self.taken.entry(*s).or_default().push(at));
        what.fields.iter().for_each(|f| self.fields.entry(*f).or_default().push(at));
    }

    /// What `other` saw written, too.
    fn add(&mut self, other: &Log) {
        fn both(now: &mut Vec<Moment>, more: &[Moment]) {
            now.extend(more);
            now.sort_unstable();
            now.dedup();
        }
        both(&mut self.all, &other.all);
        other.entries.iter().for_each(|(s, all)| both(self.entries.entry(*s).or_default(), all));
        other.taken.iter().for_each(|(s, all)| both(self.taken.entry(*s).or_default(), all));
        other.fields.iter().for_each(|(f, all)| both(self.fields.entry(*f).or_default(), all));
    }

    /// What was written since `since`.
    fn since(&self, since: Moment) -> Writes {
        let new = |all: &Vec<Moment>| all.last().is_some_and(|m| *m >= since);
        Writes {
            all: new(&self.all),
            entries: self.entries.iter().filter(|(_, all)| new(all)).map(|(s, _)| *s).collect(),
            taken: self.taken.iter().filter(|(_, all)| new(all)).map(|(s, _)| *s).collect(),
            fields: self.fields.iter().filter(|(_, all)| new(all)).map(|(f, _)| *f).collect(),
        }
    }
}

/// Where a body stands: what it knows of its names, of terms and of the world.
#[derive(Clone)]
pub(super) struct Stand<'p> {
    pub(super) env: Vec<(&'p str, Val)>,
    pub(super) facts: Facts,
    pub(super) log: Log,
    /// Whether it comes to what is next, for what could have failed before.
    pub(super) hang: Flow,
    /// The same, for a `return` before.
    pub(super) left: Flow,
    /// Nothing comes next: it has returned or failed.
    pub(super) is_gone: bool,
}

impl<'p> Walk<'_, 'p> {
    /// Runs each of `ways` from where the body stands, one of which happens, and goes on where they come together: with the
    /// value of whichever it was.
    pub(super) fn one_of<'w>(&mut self, ways: impl IntoIterator<Item = Way<'w, Self>>) -> Option<Val> {
        let (start, since) = (self.stand.clone(), self.next);
        let (mut ends, mut values) = (Vec::new(), Vec::new());
        for way in ways {
            self.stand = start.clone();
            let v = way(self);
            values.extend(v.filter(|_| !self.stand.is_gone));
            self.stand.env.truncate(start.env.len());
            ends.push(self.stand.clone());
        }
        self.meet(start, since, ends);
        values.into_iter().reduce(Val::or)
    }

    pub(super) fn meet(&mut self, start: Stand<'p>, since: Moment, ends: Vec<Stand<'p>>) {
        let hang = ends.iter().fold(Flow::default(), |out, s| out.join(s.hang.clone()));
        let left = ends.iter().fold(Flow::default(), |out, s| out.join(s.left.clone()));
        let mut live = ends.into_iter().filter(|s| !s.is_gone);
        let Some(first) = live.next() else {
            self.stand = Stand { hang, left, is_gone: true, ..start };
            return;
        };
        let rest: Vec<Stand<'p>> = live.collect();
        self.stand = Stand { hang, left, ..first };
        if rest.is_empty() {
            return;
        }
        let mut written = self.stand.log.since(since);
        let mut log = self.stand.log.clone();
        for other in rest {
            log.add(&other.log);
            written.add(&other.log.since(since));
            for ((_, v), (_, w)) in self.stand.env.iter_mut().zip(other.env) {
                *v = std::mem::take(v).or(w);
            }
            self.stand.facts = self.stand.facts.shared(&other.facts);
        }
        // What stands in a place that one of them wrote is not known, nor what was read there since.
        self.stand.log = log;
        self.written(&written);
    }

    /// Runs `round` as often as a loop may, none included: until one more brings nothing new.
    pub(super) fn again(&mut self, round: &mut dyn FnMut(&mut Self)) {
        let mut start = self.stand.clone();
        let mut written = Writes::default();
        loop {
            self.stand = start.clone();
            let since = self.next;
            self.written(&written);
            let begun = self.stand.log.clone();
            let inside = self.next;
            round(self);
            let mut more = written.clone();
            more.add(&self.stand.log.since(inside));
            self.stand.env.truncate(start.env.len());
            let end = std::mem::replace(&mut self.stand, start.clone());
            let mut next = start.clone();
            for ((_, v), (_, w)) in next.env.iter_mut().zip(end.env) {
                *v = std::mem::take(v).or(outside(&end.facts, w, since));
            }
            next.hang.add(end.facts.closed(end.hang, since));
            next.left.add(end.facts.closed(end.left, since));
            let is_same = |a: &Stand<'p>, b: &Stand<'p>| {
                a.hang == b.hang && a.left == b.left && a.env.iter().zip(&b.env).all(|((_, v), (_, w))| v == w)
            };
            let is_done = more == written && is_same(&next, &start);
            (start, written) = (next, more);
            if is_done {
                self.stand = start;
                self.stand.log = begun;
                return;
            }
        }
    }

    /// A number that nothing had before.
    pub(super) fn fresh(&mut self) -> Moment {
        self.next += 1;
        self.next - 1
    }

    /// The present moment: whoever reads a place now sees every write so far.
    pub(super) fn now(&self) -> Moment {
        self.next - 1
    }

    pub(super) fn written(&mut self, what: &Writes) {
        if !what.is_none() {
            let at = self.fresh();
            self.stand.log.write(what, at);
        }
    }
}

/// `v` where nothing from `since` on has a name.
pub(super) fn outside(facts: &Facts, v: Val, since: Moment) -> Val {
    let named = |t: Term| Some(facts.name(&t)).filter(|t| !t.is_since(since));
    let kept = |all: &[Fact]| -> Vec<Fact> { all.iter().filter(|f| !f.is_since(since)).cloned().collect() };
    Val {
        flow: facts.closed(v.flow, since),
        apart: v.apart.map(|a| Apart { whose: facts.outside(a.whose, since), ..a }),
        each: v.each.map(|e| {
            Rc::new(Each { from: e.from.filter(|(_, _, read)| *read < since), known: kept(&e.known), ..(*e).clone() })
        }),
        // What it says of a place is of a moment that is still to be told from others.
        term: v.term.and_then(named).filter(|_| v.at < since),
        at: v.at,
        fields: v.fields.into_iter().filter_map(|(i, t)| Some((i, named(t)?))).collect(),
        inside: v.inside.map(|x| Rc::new(outside(facts, (*x).clone(), since))),
        there: Rc::new(kept(&v.there)),
        truths: Rc::new(Truths { yes: kept(&v.truths.yes), no: kept(&v.truths.no) }),
    }
}
