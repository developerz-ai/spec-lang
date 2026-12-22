//! What is to be shown, and the shape of a proof of it.

use crate::term::{Bank, Term, TermId};
use std::collections::BTreeSet;

/// Show `goal` from `hyps`. All are closed `Bool` terms of `bank`.
#[derive(Clone, Debug)]
pub struct Problem {
    pub bank: Bank,
    pub hyps: Vec<TermId>,
    pub goal: TermId,
}

/// A fact of a branch, by position: the hypotheses, then the negated goal,
/// then what each step since the root of the tree added on this branch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FactId(pub u32);

/// A step that adds one fact. `rule.rs` says which, and why it is one.
///
/// `fresh` is the number of a variable the rule makes up. It must be above
/// every variable in the branch's facts and in the terms the rule is given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rule {
    /// One part of an `And` fact.
    Conjunct { and: FactId, at: u32 },
    /// A `Not` fact, with the `Not` moved one operator inwards.
    Negate { not: FactId },
    /// A term that is true by equality reasoning on `uses`.
    Congruence { uses: Vec<FactId>, gives: TermId },
    /// A `Le` or integer `Eq` that `by` times over is the sum of `uses`, each times its factor.
    Linear { uses: Vec<(FactId, i128)>, by: i128, gives: TermId },
    /// A `Forall` fact at one value.
    Instance { forall: FactId, at: TermId },
    /// An `Exists` fact at a made-up value.
    Witness { exists: FactId, fresh: u32 },
    /// A data value was built by one of its constructors.
    Exhaust { of: TermId },
    /// A value known by `Is` to be built by a constructor is that constructor on its own fields.
    Shape { is: FactId },
    /// What `Mod` means, with a made-up quotient.
    Modulo { of: TermId, fresh: u32 },
    /// `Has`, `Get` or `Agg` of a collection, by the last operation that made the collection.
    Read { of: TermId },
    /// Two maps are equal, or differ at a made-up key.
    Differ { left: TermId, right: TermId, fresh: u32 },
    /// One sum is at most the other, or weighs more at a made-up member.
    SumLe { left: TermId, right: TermId, fresh: u32 },
    /// One member weighs at most the whole sum, or a made-up member weighs less than 0.
    SumMember { sum: TermId, member: TermId, fresh: u32 },
}

/// Why a branch has no interpretation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Closing {
    /// Equality reasoning on these facts makes two different constants equal.
    Congruence(Vec<FactId>),
    /// These facts, each times its factor, add up to `n <= 0` for a constant `n > 0`.
    Arith(Vec<(FactId, i128)>),
}

/// One line of a certificate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Rule(Rule),
    /// One branch for each part of an `Or` fact, in order; the part is its next fact.
    Split(FactId),
    /// A branch where the closed `Bool` term is true, then one where its `Not` is.
    Cut(TermId),
    /// Ends the branch. The next step belongs to the last opened branch that has none yet.
    Close(Closing),
}

/// A proof, as the tree of its steps written out from the root, first branch
/// first. A list and not a tree: nothing that reads, compares or drops it recurses.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cert {
    /// Terms the steps name beyond those in the bank of the root's branch
    /// ([`crate::Branch::new`]), numbered on from its size. None may be in
    /// that bank, or twice in the list.
    pub terms: Vec<Term>,
    pub steps: Vec<Step>,
}

/// What a proof leaned on.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Used {
    /// The hypotheses named by some step, by position. The others are not needed.
    pub hyps: BTreeSet<u32>,
    /// Whether the negated goal was named. If not, the hypotheses contradict each other. If it was, nothing
    /// is known about them: they may contradict each other all the same.
    pub goal: bool,
}
