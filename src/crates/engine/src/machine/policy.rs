//! Which of the things that could happen next do: a law tries many, a test one.

use spec_lang_ir::RuleId;

#[derive(Clone, Debug, Default)]
pub struct Policy {
    pub timers: Timers,
    /// A delivery that was made may be made once more.
    pub again: bool,
    /// Calls to the outside are lost now and then.
    pub outside: bool,
    /// And the process stops in one, or between two things that happen.
    pub crash: bool,
    /// A turn of a run is one new step of it. Otherwise it is the attempt to its end.
    pub steps: bool,
    /// Of what is due at one time any may come first, as [`Picks`] says. Otherwise it is the one that stands first in the
    /// source.
    ///
    /// [`Picks`]: spec_lang_world::choice::Picks
    pub ties: bool,
    /// How many things fall due in one advance of the clock: it ends with the last of them. A timer of a second and an
    /// advance of a week would be half a million.
    pub most_due: Option<u32>,
}

/// The rules with a trigger of time that fire.
#[derive(Clone, Debug, Default)]
pub enum Timers {
    #[default]
    All,
    Only(Vec<RuleId>),
}
