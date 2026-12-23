//! What `spec-lang test` runs: cases, tests and laws.

use super::{DeclInfo, Param};
use crate::expr::{Args, Block, Expect, Expr, Place};
use crate::ids::*;
use crate::ty::{TraceSet, Ty};
use spec_lang_syntax::Span;

/// One `@cases` row: arguments in parameter order (`None`: the default) and
/// what the call must give.
#[derive(Debug)]
pub struct Case {
    pub args: Args,
    pub expect: Expect,
    /// The whole `args -> value` text, for reports.
    pub span: Span,
}

#[derive(Debug)]
pub struct TestDecl {
    pub info: DeclInfo,
    /// Generated from their types when the test has no `@cases`: a property.
    pub params: Vec<Param>,
    /// The written type of what the body returns: what a `@cases` row compares.
    pub result: Option<Ty>,
    pub given: Vec<Given>,
    pub cases: Vec<Case>,
    pub body: Block,
}

/// One `@given` item, applied left to right.
#[derive(Debug)]
pub enum Given {
    /// `seats[7] -> Free`. An empty path is the whole state.
    Place { place: Place, value: Expr, span: Span },
    /// Another test's end world.
    Test { test: TestId, span: Span },
    /// `clock.at(0s)`: a call of a test's operation.
    Do { call: Expr, span: Span },
    /// `FrozenClock(5s)`: this pretend runs for its handler, in the test and those that start from it.
    Install { pretend: PretendId, args: Args, span: Span },
}

impl Given {
    pub fn span(&self) -> Span {
        match self {
            Given::Place { span, .. }
            | Given::Test { span, .. }
            | Given::Do { span, .. }
            | Given::Install { span, .. } => *span,
        }
    }
}

#[derive(Debug)]
pub struct LawDecl {
    pub info: DeclInfo,
    /// Every parameter; at most two have type [`Ty::Trace`], and those name the same rules. Without one the law is checked
    /// on drawn values and one world.
    pub params: Vec<Param>,
    /// The world every trace starts from. Empty: any that the types, the flows and the laws allow.
    pub given: Vec<Given>,
    pub body: Expr,
}

impl LawDecl {
    /// The first trace parameter's index and the rules it names, which a second one names too.
    pub fn trace(&self) -> Option<(usize, &TraceSet)> {
        self.traces().next()
    }

    /// Every trace parameter's index and rules.
    pub fn traces(&self) -> impl Iterator<Item = (usize, &TraceSet)> {
        self.params.iter().enumerate().filter_map(|(i, p)| match &p.ty {
            Ty::Trace(set) => Some((i, set)),
            _ => None,
        })
    }

    /// Whether the law compares two runs, `a: Trace[..], b: Trace[..]`.
    pub fn is_of_pairs(&self) -> bool {
        self.traces().count() == 2
    }

    /// The parameters that are no trace.
    pub fn others(&self) -> impl Iterator<Item = &Param> {
        self.params.iter().filter(|p| !matches!(p.ty, Ty::Trace(_)))
    }
}
