//! What a diagnostic says beyond where and what: the contract of
//! `docs/idea/07-agent-loop.md`, one type per field. Everything is in source
//! form, as an author writes it, so that this crate knows no value and no engine.

use crate::Edit;

/// A run that breaks a claim, shrunk, and enough of it to run it again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Counterexample {
    pub replay: Replay,
    pub start: Start,
    /// The calls of the trace, each with its reply: `pay(#1, 5) -> fail Insufficient`.
    pub trace: Vec<String>,
    /// The fewest calls of the trace after which the claim is false; 0: it is false at the start.
    pub broke_at: usize,
    /// What the call that broke it changed: `board.tasks[2]: absent -> Task(...)`.
    pub changed: Vec<String>,
    /// The claim's other parameters, by name.
    pub with: Vec<(String, String)>,
    /// How many calls it had when it was found, and how many are left.
    pub shrunk: (usize, usize),
    /// The same run as a test to paste.
    pub test: String,
}

/// Whether it can be run again by itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Replay {
    /// Nobody was asked to keep it.
    #[default]
    Unasked,
    /// By its handle, `c:7d41...`.
    By(String),
    /// It has a value that nobody is shown, so no file has it.
    Hidden,
}

impl Replay {
    pub fn handle(&self) -> Option<&str> {
        if let Replay::By(handle) = self { Some(handle) } else { None }
    }
}

/// The world a counterexample starts in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Start {
    /// Every state and its value.
    pub world: Vec<(String, String)>,
    pub reached: Reached,
}

/// How a program gets to a start world.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reached {
    /// By these calls from the initial world; without any, it is the initial world.
    By(Vec<String>),
    /// By none that a search of this size found, as `bounded(6)`: the program may never get there.
    NotFound { within: String },
    /// Nobody looked.
    NotSearched,
    /// The law's `@given` says that it starts there.
    Given,
}

/// One side of a contradiction. A contradiction does not say which side is wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suspect {
    pub kind: SuspectKind,
    pub decl: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SuspectKind {
    Body,
    Law,
    Example,
    Assumption,
}

impl SuspectKind {
    pub fn as_str(self) -> &'static str {
        match self {
            SuspectKind::Body => "body",
            SuspectKind::Law => "law",
            SuspectKind::Example => "example",
            SuspectKind::Assumption => "assumption",
        }
    }
}

/// An answer that was tried. There is no other kind: a proposal nobody ran is
/// an [`Alternative`](crate::Alternative).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fix {
    pub does: String,
    pub edits: Vec<Edit>,
    pub effect: Effect,
    pub checked: Checked,
}

/// What an edit does to what the program promises.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Strengthens,
    Preserves,
    Weakens,
    /// Undecided. Never applied without its author, as [`Effect::Weakens`] is not.
    Unknown,
}

impl Effect {
    pub fn as_str(self) -> &'static str {
        match self {
            Effect::Strengthens => "strengthens",
            Effect::Preserves => "preserves",
            Effect::Weakens => "weakens",
            Effect::Unknown => "unknown",
        }
    }
}

/// What came of running the program with a fix in it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Checked {
    pub green: u32,
    pub red: u32,
    /// Callers that no longer compile.
    pub breaks: Vec<String>,
}

/// How a claim is known, before and after what the diagnostic reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Evidence {
    pub before: String,
    pub after: String,
    /// What the level after rests on: `solver`, `backend:rust@...`.
    pub trusts: Vec<String>,
}

/// What an answer took.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cost {
    /// Checks run, and checks whose stored result still held.
    pub ran: u32,
    pub cached: u32,
    /// Steps of the evaluator and of the prover.
    pub steps: u64,
    /// Fixes tried and not offered, because they did not hold.
    pub dropped: u32,
    /// Edits that could be a fix and were not tried: the search has an end.
    pub untried: u32,
}

/// The hole a run reached.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hole {
    pub name: String,
    /// What the names in scope held when the run stopped there.
    pub live: Vec<(String, String)>,
}
