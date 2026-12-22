//! What follows from facts by equality alone.
//!
//! A [`Closure`] puts terms into classes. One invariant carries it: *in every
//! interpretation that makes the facts true, two terms of one class have one
//! value.* Classes are only ever joined, in [`Closure::join`], and every call
//! of it below says why the two sides are equal. When a class holds two
//! constants that differ, the facts have no such interpretation: `conflict`.
//!
//! A binder's body is not entered: its terms are about a value, not one value.

use crate::budget::spend;
use crate::fault::Fault;
use crate::term::{Bank, Op, TermId};
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

/// What some facts make equal: [`crate::Branch::classes`] makes one.
#[derive(Debug)]
pub struct Closure<'a> {
    bank: &'a Bank,
    /// Towards the class's name, its least member, which is not a key.
    parent: BTreeMap<TermId, TermId>,
    /// By class name: a member that is a constant or a constructor on its fields.
    /// Two of these with one operator and no arguments are one term.
    built: BTreeMap<TermId, TermId>,
    conflict: bool,
}

impl<'a> Closure<'a> {
    /// The classes the closed terms `facts` force, over their subterms and those of `about`.
    pub(crate) fn of(bank: &'a Bank, facts: &[TermId], about: &[TermId], visits: &mut u64) -> Result<Self, Fault> {
        let mut terms = BTreeSet::from([Bank::TRUE, Bank::FALSE]);
        let mut work: Vec<TermId> = facts.iter().chain(about).copied().collect();
        let mut size = 0;
        while let Some(t) = work.pop() {
            if terms.insert(t) {
                let term = bank.term(t)?;
                size += 1 + term.args.len();
                work.extend_from_slice(bank.unbound_args(term));
            }
        }
        let mut classes = Closure { bank, parent: BTreeMap::new(), built: BTreeMap::new(), conflict: false };
        for &t in &terms {
            if matches!(bank.term(t)?.op, Op::True | Op::False | Op::Int(_) | Op::Lit(..) | Op::Con(_)) {
                classes.built.insert(t, t);
            }
        }
        for &fact in facts {
            classes.join(fact, Bank::TRUE)?; // it is a fact
        }
        // Every round but the last joins classes, so there are no more rounds than terms.
        loop {
            spend(visits, size)?;
            let joined = classes.parent.len();
            let mut alike: BTreeMap<(&Op, Vec<TermId>), TermId> = BTreeMap::new();
            // What a term says of its arguments goes down, what they say of it goes up.
            for &t in terms.iter().rev() {
                classes.evaluate(t)?;
            }
            for &t in &terms {
                classes.evaluate(t)?;
                let term = bank.term(t)?;
                let mut args = term.args.clone();
                for a in args.iter_mut().take(bank.unbound_args(term).len()) {
                    *a = classes.name(*a);
                }
                match alike.entry((&term.op, args)) {
                    Entry::Occupied(other) => classes.join(t, *other.get())?, // one operator on equal arguments, one body
                    Entry::Vacant(first) => _ = first.insert(t),
                }
            }
            if classes.conflict || classes.parent.len() == joined {
                return Ok(classes);
            }
        }
    }

    pub fn bank(&self) -> &'a Bank {
        self.bank
    }

    /// The facts cannot all be true.
    pub fn conflict(&self) -> bool {
        self.conflict
    }

    /// The facts make the two equal, by equality alone. Both must be among the terms of [`crate::Branch::classes`].
    pub fn same(&mut self, a: TermId, b: TermId) -> bool {
        self.name(a) == self.name(b)
    }

    /// The name of the term's class. A walk leaves half the way to the next one, so chains stay short.
    fn name(&mut self, mut t: TermId) -> TermId {
        while let Some(&up) = self.parent.get(&t) {
            let Some(&above) = self.parent.get(&up) else { return up };
            self.parent.insert(t, above);
            t = above;
        }
        t
    }

    fn built(&mut self, t: TermId) -> Result<Option<(&'a Op, &'a [TermId])>, Fault> {
        let name = self.name(t);
        let Some(&b) = self.built.get(&name) else { return Ok(None) };
        let term = self.bank.term(b)?;
        Ok(Some((&term.op, &term.args)))
    }

    /// Makes one class of two whose members are equal.
    fn join(&mut self, a: TermId, b: TermId) -> Result<(), Fault> {
        let mut work = vec![(a, b)];
        while let Some((a, b)) = work.pop() {
            let (a, b) = (self.name(a), self.name(b));
            let (a, b) = (a.min(b), a.max(b));
            if a == b {
                continue;
            }
            if let (Some((x, xs)), Some((y, ys))) = (self.built(a)?, self.built(b)?) {
                if x == y {
                    // One constructor. A tree is built one way: equal values have equal fields.
                    work.extend(xs.iter().copied().zip(ys.iter().copied()));
                } else {
                    // Different constants, or different constructors.
                    self.conflict = true;
                }
            }
            if let Some(built) = self.built.remove(&b) {
                self.built.entry(a).or_insert(built);
            }
            self.parent.insert(b, a);
        }
        Ok(())
    }

    /// Joins `t` with what its operator gives on what is known of its
    /// arguments, and the arguments with what `t` being true or false says.
    fn evaluate(&mut self, t: TermId) -> Result<(), Fault> {
        const TRUE: TermId = Bank::TRUE;
        const FALSE: TermId = Bank::FALSE;
        let term = self.bank.term(t)?;
        match (&term.op, term.args.as_slice()) {
            (Op::Eq, &[a, b]) => {
                if self.same(a, b) {
                    self.join(t, TRUE)?;
                } else if self.same(t, TRUE) {
                    self.join(a, b)?;
                } else if let (Some((x, _)), Some((y, _))) = (self.built(a)?, self.built(b)?)
                    && x != y
                {
                    self.join(t, FALSE)?; // different constants, or different constructors
                }
            }
            (Op::Not, &[a]) => {
                for (this, that) in [(TRUE, FALSE), (FALSE, TRUE)] {
                    if self.same(a, this) {
                        self.join(t, that)?;
                    }
                    if self.same(t, this) {
                        self.join(a, that)?;
                    }
                }
            }
            (Op::And, all) => self.connective(t, all, TRUE, FALSE)?,
            (Op::Or, all) => self.connective(t, all, FALSE, TRUE)?,
            (Op::Ite, &[c, a, b]) => {
                if self.same(c, TRUE) {
                    self.join(t, a)?;
                } else if self.same(c, FALSE) {
                    self.join(t, b)?;
                }
            }
            (Op::Sel(c, n), &[a]) => {
                if let Some((Op::Con(d), fields)) = self.built(a)?
                    && c == d
                    && let Some(&field) = fields.get(*n as usize)
                {
                    self.join(t, field)?; // the field it was built with
                }
            }
            (Op::Is(c), &[a]) => {
                if let Some((Op::Con(d), _)) = self.built(a)? {
                    self.join(t, if c == d { TRUE } else { FALSE })?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// `And` with `unit` true and `zero` false, `Or` the other way round: one
    /// `zero` decides it, `unit`s change nothing.
    fn connective(&mut self, t: TermId, all: &[TermId], unit: TermId, zero: TermId) -> Result<(), Fault> {
        if all.iter().any(|&a| self.same(a, zero)) {
            return self.join(t, zero);
        }
        let mut open = all.iter().copied().filter(|&a| !self.same(a, unit));
        match (open.next(), open.next()) {
            (None, _) => self.join(t, unit),
            // The others do not decide it, so it is this one.
            (Some(last), None) => self.join(t, last),
            _ if self.same(t, unit) => all.iter().try_for_each(|&a| self.join(a, unit)), // no `zero` among them
            _ => Ok(()),
        }
    }
}
