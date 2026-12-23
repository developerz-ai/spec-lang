//! Events: what a rule announces, and who hears it (card, Rules and effects).

use super::{DeclInfo, Param};
use crate::ids::RuleId;

/// `event placed(order: Order);`.
#[derive(Debug)]
pub struct EventDecl {
    pub info: DeclInfo,
    pub params: Vec<Param>,
    /// In module, then source order: the order they run in.
    pub listeners: Vec<Listener>,
}

/// A rule or a task with `@on(event)`.
#[derive(Clone, Debug)]
pub struct Listener {
    pub rule: RuleId,
    /// By its parameters: the event's parameter of the same name, `None` for its default.
    pub args: Vec<Option<u32>>,
}
