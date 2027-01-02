//! Which of the things that could happen next do: a law tries many, a test one.

use super::faults::Planned;
use spec_lang_ir::RuleId;

#[derive(Clone, Debug, Default)]
pub struct Policy {
    pub timers: Timers,
    /// A delivery that was made may be made once more.
    pub again: bool,
    /// Which calls to the outside go wrong.
    pub outside: Outside,
    /// The process may stop in one that is drawn to go wrong, or between two things that happen.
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
    /// Time passes only while nothing waits ([`spec_lang_ir::laws::is_prompt`]).
    pub prompt: bool,
}

/// What becomes of the calls to the outside.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Outside {
    /// What a test asked for: `net.drop(1)`.
    #[default]
    AsAsked,
    /// Now and then one is lost.
    Drawn,
    Planned(Planned),
}

/// The rules with a trigger of time that fire.
#[derive(Clone, Debug, Default)]
pub enum Timers {
    #[default]
    All,
    Only(Vec<RuleId>),
}
