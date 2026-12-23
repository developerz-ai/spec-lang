//! Flows: which moves between the variants of a sum are legal, and by whom (card, Flows).

use super::{DeclInfo, Subject};
use crate::expr::Place;
use crate::ids::{FlowId, RuleId, TypeId};
use spec_lang_syntax::Span;

/// `flow Life(at: Task.status);`: the field is a sum, and only these moves of it are legal.
#[derive(Debug)]
pub struct FlowDecl {
    pub info: DeclInfo,
    pub record: TypeId,
    /// Index of the field in the record.
    pub field: u32,
    pub edges: Vec<Edge>,
}

/// `@edge(from -> to, via: rule, by: subject)` or `@edge(from -> to, after: 7d)`.
#[derive(Clone, Debug)]
pub struct Edge {
    /// Tags of the sum.
    pub from: u32,
    pub to: u32,
    /// The rule that may take it.
    pub via: Option<RuleId>,
    /// Who may.
    pub by: Option<Subject>,
    /// Where `by: subject` stands.
    pub by_at: Option<Span>,
    /// It is taken by itself this many nanoseconds after the place took `from`.
    pub after: Option<i128>,
    pub span: Span,
}

/// A move the body of a rule certainly tries, at a place its parameters name: it can be refused before the body runs.
#[derive(Debug)]
pub struct EntryMove {
    pub flow: FlowId,
    pub place: Place,
    /// The tag, when the source writes a variant.
    pub to: Option<u32>,
}
