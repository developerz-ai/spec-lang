//! What a value is, where that can be said without running anything: `Task[id].owner`, `by`. Two terms that are one are the
//! same value, so what is known of the first is known of the second.
//!
//! A place changes, and a term does not: it names what stood there at one moment. `Task[id].owner` before a write to
//! `owner` and behind it are two terms.

use super::Group;
use spec_lang_ir::{ConstId, DeclInfo, FnId, Program, StateId, TypeId, next_id};
use std::rc::Rc;

/// A moment of a body, and the number of a name that a body binds: both count up together, so that of two of them the later
/// has the larger one. `0` is the moment a call begins.
pub(super) type Moment = u32;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Term {
    /// A parameter of the declaration.
    Param(u32),
    Const(ConstId),
    /// What a body calls by a name.
    Local(Moment),
    /// Each item of a collection, in what is known of all of them.
    Item,
    /// What a `Map` of rows has under a key.
    Row(StateId, Moment, Rc<Term>),
    /// The one row that a state is.
    Whole(StateId, Moment),
    /// A field. The moment is that of the last write to it; of what is no place, `0`.
    Field(Rc<Term>, TypeId, u32, Moment),
    /// What a `fn` gives, which reads the world as it was then.
    Call(FnId, Moment, Vec<Term>),
}

impl Term {
    pub(super) fn parts(&self) -> &[Term] {
        match self {
            Term::Param(_) | Term::Const(_) | Term::Local(_) | Term::Item | Term::Whole(..) => &[],
            Term::Row(_, _, t) | Term::Field(t, ..) => std::slice::from_ref(&**t),
            Term::Call(_, _, args) => args,
        }
    }

    /// The same with other parts, each what `f` gives; `None` when it gives none.
    fn with_parts(&self, f: &mut dyn FnMut(&Term) -> Option<Term>) -> Option<Term> {
        Some(match self {
            Term::Row(s, at, k) => Term::Row(*s, *at, Rc::new(f(k)?)),
            Term::Field(of, ty, i, at) => Term::Field(Rc::new(f(of)?), *ty, *i, *at),
            Term::Call(g, at, args) => Term::Call(*g, *at, args.iter().map(f).collect::<Option<_>>()?),
            leaf => leaf.clone(),
        })
    }

    /// The same with `f` of each part that it has an answer for in its place; `None` where that says so.
    pub(super) fn replaced(&self, f: &dyn Fn(&Term) -> Option<Option<Term>>) -> Option<Term> {
        match f(self) {
            Some(other) => other,
            None => self.with_parts(&mut |t| t.replaced(f)),
        }
    }

    /// Whether it is of a place of the world, which a write changes.
    pub(super) fn is_of_a_place(&self) -> bool {
        match self {
            Term::Row(..) | Term::Whole(..) => true,
            Term::Field(of, ..) => of.is_of_a_place(),
            _ => false,
        }
    }

    /// Whether it names a moment, or a name, from `since` on.
    pub(super) fn is_since(&self, since: Moment) -> bool {
        let own = match self {
            Term::Local(at) | Term::Row(_, at, _) | Term::Whole(_, at) | Term::Field(_, _, _, at) => *at >= since,
            Term::Call(_, at, _) => *at >= since,
            Term::Param(_) | Term::Const(_) | Term::Item => false,
        };
        own || self.parts().iter().any(|t| t.is_since(since))
    }

    /// The simplest of what is one value is the one to call it by: what the caller of a body can say too, before what only
    /// the body names.
    fn weight(&self) -> u32 {
        let own = if matches!(self, Term::Local(_) | Term::Item) { 64 } else { 1 };
        self.parts().iter().fold(own, |sum, t| sum.saturating_add(t.weight()))
    }

    /// It among all terms, by what is declared: where in the text that stands says nothing.
    pub(super) fn place(&self, by_name: &ByName) -> (u32, Vec<u32>) {
        let mut out = Vec::new();
        self.spell(by_name, &mut out);
        (self.weight(), out)
    }

    fn spell(&self, by_name: &ByName, out: &mut Vec<u32>) {
        let at = |of: &[u32], i: usize, id: u32| of.get(i).copied().unwrap_or(id);
        match self {
            Term::Param(i) => out.extend([0, *i]),
            Term::Const(c) => out.extend([1, at(&by_name.consts, c.index(), c.0)]),
            Term::Local(n) => out.extend([2, *n]),
            Term::Item => out.push(3),
            Term::Row(s, m, _) => out.extend([4, at(&by_name.states, s.index(), s.0), *m]),
            Term::Whole(s, m) => out.extend([5, at(&by_name.states, s.index(), s.0), *m]),
            Term::Field(_, ty, i, m) => out.extend([6, at(&by_name.types, ty.index(), ty.0), *i, *m]),
            Term::Call(f, m, _) => out.extend([7, at(&by_name.fns, f.index(), f.0), *m]),
        }
        self.parts().iter().for_each(|t| t.spell(by_name, out));
    }

    fn size(&self) -> usize {
        self.parts().iter().fold(1, |sum, t| sum.saturating_add(t.size()))
    }

    /// Larger than what somebody writes: what calls itself makes one more of a row, `tasks[tasks[id].up]`, each time.
    pub(super) fn is_too_large(&self) -> bool {
        self.size() > 16
    }
}

/// The place of each declaration among those of its kind, by its name.
#[derive(Debug, Default)]
pub(super) struct ByName {
    pub(super) consts: Vec<u32>,
    pub(super) states: Vec<u32>,
    pub(super) types: Vec<u32>,
    pub(super) fns: Vec<u32>,
}

impl ByName {
    pub(super) fn of(p: &Program) -> ByName {
        fn places<'a>(p: &Program, all: impl Iterator<Item = &'a DeclInfo>) -> Vec<u32> {
            let names: Vec<String> = all.map(|d| p.qualified(d)).collect();
            let before = |name: &String| names.iter().filter(|x| *x < name).count();
            names.iter().map(|x| next_id(before(x))).collect()
        }
        ByName {
            consts: places(p, p.consts.iter().map(|d| &d.info)),
            states: places(p, p.states.iter().map(|d| &d.info)),
            types: places(p, p.types.iter().map(|d| &d.info)),
            fns: places(p, p.fns.iter().map(|d| &d.info)),
        }
    }
}

/// How to call what has several names.
#[derive(Debug, Default)]
pub(super) struct Naming {
    pub(super) by_name: Rc<ByName>,
    /// What says whose rows a parameter may have, `users[by].org`. Whoever calls knows it by that, so a row that is of one
    /// of these is called so.
    pub(super) theirs: Vec<Term>,
    /// What a `fn` says of a parameter for each group, `orgs_of(by)`: all whose rows they may have.
    pub(super) sets: Vec<(Group, Term)>,
}

/// Something that holds of terms.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Fact {
    Same(Term, Term),
    /// The first is in the second, a set.
    Within(Term, Term),
}

impl Fact {
    pub(super) fn is_since(&self, since: Moment) -> bool {
        let (Fact::Same(a, b) | Fact::Within(a, b)) = self;
        a.is_since(since) || b.is_since(since)
    }

    pub(super) fn replaced(&self, f: &dyn Fn(&Term) -> Option<Option<Term>>) -> Option<Fact> {
        Some(match self {
            Fact::Same(a, b) => Fact::Same(a.replaced(f)?, b.replaced(f)?),
            Fact::Within(a, b) => Fact::Within(a.replaced(f)?, b.replaced(f)?),
        })
    }
}

/// What is known where a body stands.
#[derive(Clone, Debug, Default)]
pub(super) struct Facts {
    /// What to call the first of each pair: the second is simpler, and no first is a part of a second.
    names: Vec<(Term, Term)>,
    within: Vec<(Term, Term)>,
    naming: Rc<Naming>,
}

impl Facts {
    /// Nothing is known, and what will be is called like this.
    pub(super) fn called(naming: Rc<Naming>) -> Facts {
        Facts { naming, ..Facts::default() }
    }

    /// What says whose rows a parameter may have, where `t` is that.
    pub(super) fn theirs(&self, t: &Term) -> Option<&Term> {
        self.naming.theirs.iter().find(|x| self.are_same(t, x))
    }

    /// Of those sets of `group` one that `t` is known to be in.
    pub(super) fn set_of_theirs(&self, group: Group, t: &Term) -> Option<&Term> {
        self.naming.sets.iter().find(|(of, set)| *of == group && self.is_within(t, set)).map(|(_, set)| set)
    }

    /// The simplest term for `t`: two are known to be the same when theirs is.
    pub(super) fn name(&self, t: &Term) -> Term {
        let t = t.with_parts(&mut |x| Some(self.name(x))).unwrap_or_else(|| t.clone());
        match self.names.iter().find(|(from, _)| *from == t) {
            Some((_, to)) => self.name(to),
            None => t,
        }
    }

    pub(super) fn are_same(&self, a: &Term, b: &Term) -> bool {
        self.name(a) == self.name(b)
    }

    pub(super) fn is_within(&self, t: &Term, set: &Term) -> bool {
        let (t, set) = (self.name(t), self.name(set));
        self.within.iter().any(|(x, s)| self.name(x) == t && self.name(s) == set)
    }

    /// The sets that `t` is known to be in.
    pub(super) fn sets_with(&self, t: &Term) -> Vec<Term> {
        let t = self.name(t);
        self.within.iter().filter(|(x, _)| self.name(x) == t).map(|(_, s)| self.name(s)).collect()
    }

    pub(super) fn learn(&mut self, fact: &Fact) {
        let (a, b) = match fact {
            Fact::Same(a, b) => (a, b),
            Fact::Within(t, set) => {
                self.within.push((t.clone(), set.clone()));
                return;
            }
        };
        let mut todo = vec![(a.clone(), b.clone())];
        while let Some((a, b)) = todo.pop() {
            let (a, b) = (self.name(&a), self.name(&b));
            if a == b {
                continue;
            }
            let by_name = &self.naming.by_name;
            let (from, to) = if a.place(by_name) < b.place(by_name) { (b, a) } else { (a, b) };
            // A name that has `from` in it is no longer the simplest one.
            let (stale, kept) = self.names.drain(..).partition(|(x, y)| has(x, &from) || has(y, &from));
            self.names = kept;
            todo.extend::<Vec<(Term, Term)>>(stale);
            self.names.push((from, to));
        }
    }

    pub(super) fn with(&self, more: &[Fact]) -> Facts {
        let mut out = self.clone();
        more.iter().for_each(|f| out.learn(f));
        out
    }

    /// What both say.
    pub(super) fn shared(&self, other: &Facts) -> Facts {
        let nothing = Facts::called(self.naming.clone());
        let all = self.beyond(&nothing);
        nothing.with(&all.into_iter().filter(|f| other.says(f)).collect::<Vec<_>>())
    }

    /// What is known here and was not in `before`.
    pub(super) fn beyond(&self, before: &Facts) -> Vec<Fact> {
        let same = self.names.iter().map(|(a, b)| Fact::Same(a.clone(), b.clone()));
        let within = self.within.iter().map(|(a, b)| Fact::Within(a.clone(), b.clone()));
        same.chain(within).filter(|f| !before.says(f)).collect()
    }

    fn says(&self, f: &Fact) -> bool {
        match f {
            Fact::Same(a, b) => self.are_same(a, b),
            Fact::Within(t, set) => self.is_within(t, set),
        }
    }
}

fn has(t: &Term, part: &Term) -> bool {
    t == part || t.parts().iter().any(|x| has(x, part))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(of: Term, i: u32) -> Term {
        Term::Field(Rc::new(of), TypeId(9), i, 0)
    }

    #[test]
    fn what_is_the_same_has_one_name_and_so_have_its_parts() {
        let [x, y, by] = [Term::Local(3), Term::Local(4), Term::Param(0)];
        let mut facts = Facts::default();
        facts.learn(&Fact::Same(field(x.clone(), 1), field(y.clone(), 1)));
        assert!(!facts.are_same(&x, &y));
        facts.learn(&Fact::Same(x.clone(), y.clone()));
        assert!(facts.are_same(&field(x.clone(), 7), &field(y.clone(), 7)));
        facts.learn(&Fact::Same(field(y.clone(), 1), by.clone()));
        assert_eq!(facts.name(&field(x, 1)), by);
        assert!(!facts.are_same(&y, &by));
    }

    #[test]
    fn a_set_is_known_by_every_name_of_it_and_of_what_is_in_it() {
        let set = Term::Call(FnId(1), 0, vec![Term::Param(0)]);
        let mut facts = Facts::default();
        facts.learn(&Fact::Within(field(Term::Local(3), 0), set.clone()));
        assert!(!facts.is_within(&Term::Param(1), &set));
        facts.learn(&Fact::Same(Term::Param(1), field(Term::Local(3), 0)));
        assert!(facts.is_within(&Term::Param(1), &set));
        assert_eq!(facts.sets_with(&Term::Param(1)), [set]);
    }

    #[test]
    fn two_ways_share_what_both_know() {
        let same = |i, t: Term| Fact::Same(field(Term::Local(3), i), t);
        let one = Facts::default().with(&[same(0, Term::Param(0)), same(1, Term::Param(1))]);
        let other = Facts::default().with(&[same(0, Term::Param(0)), same(1, Term::Param(2))]);
        let both = one.shared(&other);
        assert!(both.are_same(&field(Term::Local(3), 0), &Term::Param(0)));
        assert!(!both.are_same(&field(Term::Local(3), 1), &Term::Param(1)));
    }

    #[test]
    fn a_term_since_a_moment_names_one_in_any_part() {
        let row = Term::Row(StateId(0), 0, Rc::new(Term::Local(5)));
        assert!(field(row.clone(), 1).is_since(5) && !field(row, 1).is_since(6));
    }
}
