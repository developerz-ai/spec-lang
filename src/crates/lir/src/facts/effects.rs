//! What evaluating a piece of a program can do besides give a value, and when two pieces may change places.

use crate::program::Lir;
use crate::ty::ClaimId;
use spec_lang_ir::{ConstId, FnId, HandlerId, RuleId, StateId, TypeId};
use std::collections::BTreeSet;

/// Something evaluated from elsewhere: called, or run by `conform`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Callee {
    Fn(FnId),
    Rule(RuleId),
    Const(ConstId),
    /// A `where` claim, run when a value is checked against its type.
    Claim(ClaimId),
}

/// What evaluating an expression can do. Every field errs to one side: what it does not say cannot happen, the
/// evaluation budget aside (a `while` and a recursion count as able to stop, a long program does not).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Effects {
    /// The failures it can end with, by name: what `else` handles and a rule refuses with.
    pub fails: BTreeSet<String>,
    /// Those whose error is declared with a record for its data, by name and with that record: two modules may have an
    /// error of one name each.
    pub raises: BTreeSet<(String, TypeId)>,
    /// One of them can carry data, so two failures of one name can differ.
    pub fails_with_data: bool,
    /// It can end the check: a broken claim, an Int out of range, a false `assert`, no arm that matches, a primitive's
    /// argument outside its domain, a loop or a recursion without end.
    pub stops: bool,
    /// It can reach a `?hole` or a `foreign` body: a check ends `blocked` there.
    pub blocks: bool,
    pub reads: BTreeSet<StateId>,
    pub writes: BTreeSet<StateId>,
    /// The library operations it performs or reads.
    pub ops: BTreeSet<(HandlerId, u32)>,
    /// It performs an operation or, in an app, a foreign call: something outside the program sees it.
    pub outside: bool,
    /// Outer locals it reads and writes. Empty for a declaration.
    pub locals_read: BTreeSet<String>,
    pub locals_written: BTreeSet<String>,
    /// Every declaration it can evaluate, through any number of calls.
    pub calls: BTreeSet<Callee>,
    /// It calls a function value that is not a lambda written at the call, itself or through a callee.
    pub applies: bool,
    /// It makes a Text, a List, a Set or a Map that is not a literal or a copy of one that exists.
    pub allocates: bool,
}

impl Effects {
    /// Everything a program can do: what is said of a node nobody has looked into.
    pub(super) fn anything(lir: &Lir) -> Effects {
        let id = |i: usize| u32::try_from(i).unwrap_or(u32::MAX);
        let states: BTreeSet<StateId> = (0..lir.states.len()).map(|i| StateId(id(i))).collect();
        let ops = lir.handlers.iter().enumerate();
        let ops = ops.flat_map(|(h, d)| (0..d.ops.len()).map(move |k| (HandlerId(id(h)), id(k)))).collect();
        Effects {
            fails: BTreeSet::from(["any failure".to_string()]),
            fails_with_data: true,
            stops: true,
            blocks: true,
            reads: states.clone(),
            writes: states,
            ops,
            outside: true,
            applies: true,
            allocates: true,
            ..Effects::default()
        }
    }

    /// Both, one after the other or either.
    pub fn add(&mut self, o: &Effects) {
        join(&mut self.fails, &o.fails);
        join(&mut self.raises, &o.raises);
        self.fails_with_data |= o.fails_with_data;
        self.stops |= o.stops;
        self.blocks |= o.blocks;
        join(&mut self.reads, &o.reads);
        join(&mut self.writes, &o.writes);
        join(&mut self.ops, &o.ops);
        self.outside |= o.outside;
        join(&mut self.locals_read, &o.locals_read);
        join(&mut self.locals_written, &o.locals_written);
        join(&mut self.calls, &o.calls);
        self.applies |= o.applies;
        self.allocates |= o.allocates;
    }

    pub(super) fn fail(&mut self, name: &str) {
        self.fails.insert(name.to_string());
    }

    /// The same of an error of the program; `ty` is the record of its data, where it is declared with one.
    pub(super) fn raise(&mut self, name: &str, ty: Option<TypeId>) {
        self.fail(name);
        self.raises.extend(ty.map(|ty| (name.to_string(), ty)));
    }

    /// Its failures are handled here: by an `else`, a guard, a claim, a test step.
    pub(super) fn handled(mut self) -> Effects {
        self.fails.clear();
        self.raises.clear();
        self.fails_with_data = false;
        self
    }

    /// Whether the code that evaluates it needs the world or a handler at hand.
    pub fn needs_machine(&self) -> bool {
        !self.reads.is_empty() || !self.writes.is_empty() || !self.ops.is_empty()
    }

    /// Whether it can end in a failure, which `else` handles.
    pub fn can_fail(&self) -> bool {
        !self.fails.is_empty()
    }

    /// Whether it can end without a value in any way.
    pub fn halts(&self) -> bool {
        self.can_fail() || self.stops || self.blocks
    }

    /// Whether it always gives a value.
    pub fn is_total(&self) -> bool {
        !self.halts()
    }

    /// Whether it leaves something changed: a state, a handler, an outer local, the world outside.
    pub fn changes(&self) -> bool {
        !self.writes.is_empty() || self.outside || !self.locals_written.is_empty()
    }

    /// Whether it gives one value whenever and however often it is evaluated: it reads nothing that can change,
    /// changes nothing, and never ends without a value.
    pub fn is_constant(&self) -> bool {
        self.is_total() && !self.changes() && !self.needs_machine() && self.locals_read.is_empty()
    }

    /// Whether evaluating `self` and `other` in either order gives the same values, ends the same way and leaves the
    /// same behind.
    pub fn commutes(&self, other: &Effects) -> bool {
        !self.disturbs(other) && !other.disturbs(self) && self.ends_alike(other)
    }

    /// Whether `other` can tell that `self` ran before it, or the program can tell that `self` ran though `other`
    /// ended without a value. What was written before a stop is never seen: the world goes back and the check is over.
    fn disturbs(&self, other: &Effects) -> bool {
        let shared = !self.writes.is_disjoint(&other.reads)
            || !self.writes.is_disjoint(&other.writes)
            || !self.locals_written.is_disjoint(&other.locals_read)
            || !self.locals_written.is_disjoint(&other.locals_written);
        shared
            || self.outside && (!other.ops.is_empty() || other.outside || other.halts())
            || self.changes() && other.can_fail()
    }

    /// Whether, when both end without a value, it does not matter which one is reached.
    fn ends_alike(&self, other: &Effects) -> bool {
        if self.is_total() || other.is_total() {
            return true;
        }
        let ways = |f: fn(&Effects) -> bool| f(self) || f(other);
        let names: BTreeSet<&String> = self.fails.union(&other.fails).collect();
        let kinds = names.len() + usize::from(ways(|e| e.stops)) + usize::from(ways(|e| e.blocks));
        kinds == 1 && !ways(|e| e.fails_with_data)
    }
}

/// `to` with what `more` holds. Most often that is nothing, or nothing new.
fn join<T: Ord + Clone>(to: &mut BTreeSet<T>, more: &BTreeSet<T>) {
    if to.is_empty() {
        to.clone_from(more);
    } else if !more.is_subset(to) {
        to.extend(more.iter().cloned());
    }
}

/// Whether siblings with these effects may be evaluated in any order and give what left to right gives.
pub fn any_order(parts: &[Effects]) -> bool {
    parts.iter().enumerate().all(|(i, a)| parts[i + 1..].iter().all(|b| a.commutes(b)))
}
