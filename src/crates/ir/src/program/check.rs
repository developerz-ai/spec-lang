//! What `spec-lang test` runs: cases, tests and laws.

use super::{DeclInfo, Param};
use crate::expr::{Block, Expect, Expr};
use crate::ids::*;
use crate::ty::Ty;
use spec_lang_syntax::Span;

/// One `@cases` row: arguments in parameter order (`None`: the default) and
/// what the call must give.
#[derive(Debug)]
pub struct Case {
    pub args: Vec<Option<Expr>>,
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
    /// `state -> value`.
    State { state: StateId, value: Expr, span: Span },
    /// Another test's end world.
    Test { test: TestId, span: Span },
}

#[derive(Debug)]
pub struct LawDecl {
    pub info: DeclInfo,
    /// Every parameter; exactly one has type [`Ty::Trace`].
    pub params: Vec<Param>,
    pub body: Expr,
}

impl LawDecl {
    /// The trace parameter's index and the rules it names.
    pub fn trace(&self) -> Option<(usize, &[RuleId])> {
        self.params.iter().enumerate().find_map(|(i, p)| match &p.ty {
            Ty::Trace(rules) => Some((i, rules.as_slice())),
            _ => None,
        })
    }
}
