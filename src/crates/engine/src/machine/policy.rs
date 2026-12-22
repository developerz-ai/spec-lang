//! Which of the things that could happen next do: a law tries many, a test one.

use spec_lang_ir::RuleId;

#[derive(Clone, Debug, Default)]
pub struct Policy {
    pub timers: Timers,
    /// A delivery that was made may be made once more.
    pub again: bool,
}

/// The rules with a trigger of time that fire.
#[derive(Clone, Debug, Default)]
pub enum Timers {
    #[default]
    All,
    Only(Vec<RuleId>),
}
