//! Functions and rules, and the bodies that live outside spec-lang.

use super::{Case, DeclInfo, Param};
use crate::expr::Expr;
use crate::library::Trigger;
use crate::ty::Ty;
use spec_lang_syntax::Span;

#[derive(Debug)]
pub struct FnDecl {
    pub info: DeclInfo,
    pub params: Vec<Param>,
    pub result: Option<Ty>,
    /// The hole `?foreign` when [`FnDecl::foreign`] is set.
    pub body: Expr,
    pub cases: Vec<Case>,
    /// `@uses(...)` as written (`keys.read`).
    pub uses: Vec<String>,
    /// `= foreign c "raylib#IsKeyDown";`: the body lives outside spec-lang.
    pub foreign: Option<Foreign>,
}

/// `foreign <lang> "<symbol>"`: a body only a backend can run (card,
/// Functions: evidence starts at `assumed`). The interpreter blocks a check
/// that reaches one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Foreign {
    /// `c`, `rust`, `ts`, as written.
    pub lang: String,
    /// The text, as written: `raylib#IsKeyDown`.
    pub symbol: String,
    /// `foreign c "raylib#IsKeyDown"`.
    pub span: Span,
}

impl std::fmt::Display for Foreign {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "foreign {} \"{}\"", self.lang, self.symbol)
    }
}

#[derive(Debug)]
pub struct RuleDecl {
    pub info: DeclInfo,
    pub params: Vec<Param>,
    pub result: Option<Ty>,
    /// Every `@guard` clause, in written order: the first that does not hold
    /// fails the call with its error, before the body runs.
    pub guards: Vec<Guard>,
    /// The hole `?foreign` when [`RuleDecl::foreign`] is set.
    pub body: Expr,
    /// `@uses(...)` as written (`tasks.write`); recorded, not checked.
    pub uses: Vec<String>,
    /// `@on(...)` with a library's trigger: `cli("add")`, `tick(60Hz)`.
    pub triggers: Vec<Trigger>,
    /// `= foreign c "raylib#DrawCube";`.
    pub foreign: Option<Foreign>,
}

/// `@guard(cond else Error)`.
#[derive(Debug)]
pub struct Guard {
    pub cond: Expr,
    pub error: String,
    pub span: Span,
}
