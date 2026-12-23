//! Another rule in the middle of this one, at an atomic access: what two cores do (card, Machine altitude).

use crate::value::Value;
use spec_lang_ir::RuleId;

#[derive(Clone, Debug)]
pub struct Preempt {
    /// Before which atomic access of the next call, counted from 0.
    pub at_access: u32,
    pub rule: RuleId,
    pub args: Vec<Value>,
}
