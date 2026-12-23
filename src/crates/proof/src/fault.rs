//! Why a term, a rule or a certificate is refused.

use crate::cert::FactId;
use crate::term::{ConId, SortId, TermId};
use std::fmt;

/// One reason. A refusal says nothing about the goal: it may still be true.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    NoTerm(TermId),
    NoSort(SortId),
    NoCon(ConId),
    NoFact(FactId),
    /// The operator does not take arguments of these sorts, or this many.
    IllSorted,
    /// A data sort whose constructors were given before.
    Redefined(SortId),
    /// A data sort without a value: nothing can be said about it that means anything.
    Empty(SortId),
    /// A bound variable outside its binder, where a closed term is needed.
    Loose(TermId),
    /// The rule does not apply; it needs what the text says.
    Needs(&'static str),
    /// The variable is not above every variable the branch or the rule mentions.
    NotFresh(u32),
    /// The stated conclusion does not follow by this rule.
    DoesNotFollow,
    /// `i128` arithmetic left its range.
    Overflow,
    /// More terms than an id can name.
    TooMany,
    /// The [`crate::Budget`] was used up, so the certificate is not checked: neither accepted nor found wrong.
    Budget,
    /// A certificate term that the bank already holds.
    Repeated(TermId),
    /// The steps ended with a branch still open.
    Unfinished,
    /// Steps after the last branch was closed.
    Trailing,
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fault::NoTerm(t) => write!(f, "no term {}", t.0),
            Fault::NoSort(s) => write!(f, "no sort {}", s.0),
            Fault::NoCon(c) => write!(f, "no constructor {}", c.0),
            Fault::NoFact(n) => write!(f, "no fact {}", n.0),
            Fault::IllSorted => write!(f, "an operator on arguments it does not take"),
            Fault::Redefined(s) => write!(f, "sort {} is defined twice", s.0),
            Fault::Empty(s) => write!(f, "sort {} has no value", s.0),
            Fault::Loose(t) => write!(f, "term {} has a bound variable outside its binder", t.0),
            Fault::Needs(what) => write!(f, "the rule needs {what}"),
            Fault::NotFresh(v) => write!(f, "variable {v} is not fresh"),
            Fault::DoesNotFollow => write!(f, "the conclusion does not follow"),
            Fault::Overflow => write!(f, "arithmetic overflow"),
            Fault::TooMany => write!(f, "too many terms"),
            Fault::Budget => write!(f, "not checked: the budget is used up"),
            Fault::Repeated(t) => write!(f, "term {} is already in the bank", t.0),
            Fault::Unfinished => write!(f, "a branch is still open"),
            Fault::Trailing => write!(f, "steps after the last branch"),
        }
    }
}

impl std::error::Error for Fault {}

/// A refused certificate: the fault, and the step it is at (`None`: in the
/// problem or the certificate's terms).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rejected {
    pub step: Option<usize>,
    pub fault: Fault,
}

impl fmt::Display for Rejected {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.step {
            Some(n) => write!(f, "step {n}: {}", self.fault),
            None => write!(f, "{}", self.fault),
        }
    }
}

impl std::error::Error for Rejected {}
