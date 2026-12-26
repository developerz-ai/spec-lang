//! Handlers: the operations a program asks of the world outside, and what a test runs in their place
//! (card, Rules and effects).

use super::{DeclInfo, Param};
use crate::expr::Expr;
use crate::ids::{HandlerId, NoteId, PretendId};
use crate::name::Name;
use crate::native::EngineOp;
use crate::ty::{Generic, Ty};
use spec_lang_syntax::Span;

/// `handler out { rule line(text: Text); test text -> Text; }`: a group of
/// effects a library, the core or a program adds, and its operations.
#[derive(Debug)]
pub struct Handler {
    pub info: DeclInfo,
    /// `@uses(out.write)` on the handler: the effect labels it adds. A
    /// `foreign` declaration may state these and only these.
    pub labels: Vec<String>,
    pub ops: Vec<HandlerOp>,
    /// Triggers written inside it: `http.post(path)`.
    pub triggers: Vec<NoteId>,
    /// What the engine runs when no test names a pretend ([`super::Program::ready_pretends`]).
    pub pretend: Option<PretendId>,
}

#[derive(Debug)]
pub struct HandlerOp {
    pub name: String,
    pub kind: OpKind,
    pub generics: Vec<Generic>,
    /// `None`: read as a value (`out.text`); `Some`: called (`out.line(t)`).
    pub params: Option<Vec<Param>>,
    pub result: Option<Ty>,
    /// `@uses(...)` on the operation: the effects a call has.
    pub uses: Vec<String>,
    /// The error of a call that is lost: `Unreachable`. `None`: it cannot be lost.
    pub fails: Option<String>,
    /// Takes further named arguments, which travel as data: `http.call(.., topic: t)`.
    pub open: bool,
    /// Performed by the toolchain, not by a pretend.
    pub native: Option<EngineOp>,
    pub span: Span,
}

/// Who may use an operation, from the kind it is declared with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpKind {
    /// Called by rules only: it changes the world outside.
    Rule,
    /// Called by any body.
    Fn,
    /// Called by tasks only: outside, with a reply.
    Task,
    /// Read by tests only: a test handler.
    Test,
}

/// `handler PretendOut(sent: mut List[Text] = []) = { out.line(text) -> ...; }`: arms for the operations of one handler.
#[derive(Debug)]
pub struct Pretend {
    pub info: DeclInfo,
    pub handler: HandlerId,
    /// Parameters without `mut`: evaluated once, where a test installs it.
    pub config: Vec<Param>,
    /// Its state: parameters with `mut`, with their starting values. A rule called from
    /// outside commits or rolls back this state with the world.
    pub state: Vec<Param>,
    /// Of each of these whether it is a record, which only the test reads (`records.rs`): it is no part of what goes on
    /// where a test starts from another.
    pub records: Vec<bool>,
    /// Per operation of the handler, in its order: the parameter names the
    /// arm binds and its body. `None`: the pretend does not implement it.
    pub arms: Vec<Option<PretendArm>>,
}

impl Pretend {
    /// Whether it needs to be told nothing.
    pub fn is_ready(&self) -> bool {
        self.config.iter().all(|c| c.default.is_some())
    }
}

#[derive(Debug)]
pub struct PretendArm {
    pub params: Vec<Name>,
    pub body: Expr,
    pub span: Span,
}
