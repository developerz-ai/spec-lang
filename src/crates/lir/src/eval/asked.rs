//! Whether a check that passed asked anything. The engine says the same as `E-VACUOUS`; this is worked out from the
//! LIR alone, so that the one can be held against the other.

use crate::node::{Arm, Expr, ExprKind, LambdaBody, Logic, StmtKind};
use crate::prim::Prim;
use crate::program::{CheckWhat, Lir};
use crate::walk::stmts;
use spec_lang_ir::RuleId;
use spec_lang_syntax::Span;
use spec_lang_world::parallel::Tally;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

/// What the runs of a check came to of what it waits for.
#[derive(Clone, Debug, Default)]
pub(crate) struct Asked {
    /// By file, first and last byte: the left of an `implies`, met when it was true; a branch, and
    /// what a test asserts or expects, when a run came there.
    met: BTreeMap<(u32, u32, u32), bool>,
    /// What came of the calls of the rules the law traces: the rule, and whether one was accepted.
    pub(crate) calls: BTreeSet<(RuleId, bool)>,
}

impl Tally for Asked {
    fn add(&mut self, later: Self) {
        for (at, met) in later.met {
            *self.met.entry(at).or_default() |= met;
        }
        self.calls.extend(later.calls);
    }
}

/// What the machines of one worker write down of the check they run.
#[derive(Debug, Default)]
pub(crate) struct Notes {
    /// Only what stands in this text is of interest.
    text: Cell<Option<Span>>,
    seen: RefCell<Asked>,
}

impl Notes {
    pub(crate) fn of(text: Option<Span>) -> Self {
        Notes { text: Cell::new(text), ..Notes::default() }
    }

    pub(crate) fn premise(&self, at: Span, met: bool) {
        if self.text.get().is_some_and(|t| t.file == at.file && t.lo <= at.lo && at.hi <= t.hi) {
            *self.seen.borrow_mut().met.entry((at.file.0, at.lo, at.hi)).or_default() |= met;
        }
    }

    pub(crate) fn take(&self) -> Asked {
        self.seen.take()
    }

    pub(crate) fn add(&self, seen: Asked) {
        self.seen.borrow_mut().add(seen);
    }

    /// From here on another check runs.
    pub(crate) fn read(&self, text: Option<Span>) -> Option<Span> {
        self.text.replace(text)
    }
}

/// The text of a check that has premises.
pub(crate) fn text(lir: &Lir, check: &CheckWhat) -> Option<Span> {
    match check {
        CheckWhat::Case { .. } => None,
        CheckWhat::Test(t) | CheckWhat::Property(t) => Some(lir.test(*t).body.span),
        CheckWhat::Law(l) => Some(lir.law(*l).body.span),
    }
}

impl Asked {
    /// Whether nothing was asked in all the runs: every call was refused, or no premise was met.
    pub(crate) fn nothing(&self, lir: &Lir, check: &CheckWhat) -> bool {
        match check {
            CheckWhat::Case { .. } => false,
            CheckWhat::Law(l) => {
                let all_refused = !self.calls.is_empty() && self.calls.iter().all(|(_, accepted)| !accepted);
                all_refused || !self.is_asked(&lir.law(*l).body)
            }
            CheckWhat::Test(t) | CheckWhat::Property(t) => {
                let (mut says_something, mut asked) = (false, false);
                stmts(&lir.test(*t).body, &mut |s| match &s.kind {
                    StmtKind::Expr(e) => asked |= calls(e),
                    StmtKind::Assert(e) => {
                        says_something = true;
                        asked |= self.is_met(e.span) && self.is_asked(e);
                    }
                    StmtKind::Expect { subject, .. } => {
                        says_something = true;
                        asked |= self.is_met(subject.span);
                    }
                    _ => {}
                });
                says_something && !asked
            }
        }
    }

    /// Whether every call of some rule was refused.
    pub(crate) fn in_vain(&self) -> bool {
        self.calls.iter().any(|(rule, accepted)| !accepted && !self.calls.contains(&(*rule, true)))
    }

    fn is_met(&self, at: Span) -> bool {
        self.met.get(&(at.file.0, at.lo, at.hi)).copied().unwrap_or(false)
    }

    /// Whether more was asked of `e` than premises that were not met.
    fn is_asked(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Logic { op: Logic::And, left, right } => self.is_asked(left) || self.is_asked(right),
            ExprKind::Logic { op: Logic::Implies, left, right } => self.is_met(left.span) && self.is_asked(right),
            // An `implies` whose left side binds names is a `match`, or an `if`, that has `true` for whatever does not
            // match.
            ExprKind::Match { arms, .. } => {
                let is_unmet = |a: &&Arm| arms.iter().any(|b| is_implied(&a.value, &b.value));
                let (unmet, met): (Vec<&Arm>, Vec<&Arm>) = arms.iter().partition(is_unmet);
                let is_asked = |a: &&Arm| self.is_met(a.value.span) && self.is_asked(&a.value);
                unmet.is_empty() || met.iter().any(is_asked)
            }
            ExprKind::If { then, els, .. } if is_implied(els, then) => self.is_met(then.span) && self.is_asked(then),
            ExprKind::Prim { op: Prim::ListAll, args, .. } => match &args[..] {
                [_, each] => self.is_asked_of(each),
                _ => true,
            },
            _ => true,
        }
    }

    fn is_asked_of(&self, each: &Expr) -> bool {
        match &each.kind {
            ExprKind::Lambda(l) => match &l.body {
                LambdaBody::Expr(body) => self.is_asked(body),
                LambdaBody::Block(_) => true,
            },
            _ => true,
        }
    }
}

/// Whether `unmet` is what an `implies` is where its left side does not hold, and `right` its right side: `true`, which
/// stands where the whole `implies` does.
fn is_implied(unmet: &Expr, right: &Expr) -> bool {
    let (whole, part) = (unmet.span, right.span);
    matches!(unmet.kind, ExprKind::Bool(true)) && whole != part && whole.lo <= part.lo && part.hi <= whole.hi
}

/// Whether a statement calls something, whichever way it goes. What stands in a block is a statement of its own.
fn calls(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Match { arms, .. } => arms.iter().any(|a| calls(&a.value)),
        ExprKind::If { then, els, .. } => calls(then) || calls(els),
        ExprKind::Block(_) | ExprKind::Unit => false,
        _ => true,
    }
}
