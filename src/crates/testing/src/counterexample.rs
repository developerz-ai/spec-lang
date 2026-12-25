//! How one check ended, and what broke a generated one: shrunk, and as
//! values, for a tool that shows the case where a report prints it.

use crate::found::Found;
use crate::pending::Pending;
use crate::report::{Begun, CheckResult, Status};
use crate::trace::{Choice, Start, Turn};
use spec_lang_diag::Diag;
use spec_lang_engine::machine::faults::Planned;
use spec_lang_engine::watch::Came;
use spec_lang_engine::{Value, World};
use spec_lang_world::Digest;

/// A check, and what broke it.
#[derive(Clone, Debug)]
pub struct Judged {
    pub check: CheckResult,
    pub found: Option<Found>,
    /// What its runs came to. Of a check that did not pass it depends on how many of them were still begun.
    pub came: Came,
    /// Of a law what its traces took from the laws that narrow their starts ([`crate::Runner::begun`]).
    pub begun: Begun,
}

/// A check is red, and what broke it is still to be made small.
#[derive(Clone, Debug)]
pub struct Broke {
    /// Which run broke it, in words, with its seed.
    pub on: String,
    /// How many calls there are in its traces; `None` for one that takes values.
    pub calls: Option<usize>,
    /// What is wrong, of the run as it was drawn.
    pub diag: Diag,
}

/// From how many evaluation steps of one run on a check that is red says so before it makes the run smaller, which takes
/// up to some hundred runs more (`src/README.md`, Which check runs first). No verdict hangs on it, for the count itself may
/// hang on the threads: it has a constant that is worked out here for the first time.
pub(crate) const SLOW: u64 = 10_000;

/// Who hears that a check is red before it has ended.
pub type Says<'s> = &'s mut dyn FnMut(Broke);

/// What there is to say of a check while others still run.
#[derive(Debug)]
pub enum Heard<T> {
    /// It is red. How it ended follows, and nothing of another check comes between the two.
    Broke(Broke),
    Ended(T),
}

impl Judged {
    /// A check that ran once: what there is to say of it is in its result.
    pub(crate) fn plain(check: CheckResult) -> Self {
        Judged { check, found: None, came: Came::default(), begun: Begun::default() }
    }
}

/// The smallest case found that breaks a property or a law.
#[derive(Clone, Debug)]
pub enum Counterexample {
    /// The arguments of a property, in parameter order.
    Args(Vec<Value>),
    /// The trace of a law.
    Trace(BrokenTrace),
    /// The two of a law that compares them.
    Pair(BrokenPair),
}

impl Counterexample {
    /// The drawn world its traces begin in, when they do not begin where calls lead.
    pub fn drawn_start(&self) -> Option<&World> {
        match self {
            Counterexample::Args(_) => None,
            Counterexample::Trace(t) => t.start.drawn(),
            Counterexample::Pair(t) => t.start.drawn(),
        }
    }
}

/// A trace on which a law is false.
#[derive(Clone, Debug)]
pub struct BrokenTrace {
    pub start: Start,
    /// What its world draws from.
    pub seed: u64,
    /// Which of its calls to the outside go wrong, where that was planned.
    pub faults: Option<Planned>,
    /// What leads to the start of the trace. The law does not see it.
    pub prefix: Vec<Choice>,
    /// What makes the trace: its calls, and when what they cause runs.
    pub steps: Vec<Choice>,
    /// The law's other parameters.
    pub others: Vec<(String, Value)>,
    /// The fewest steps after which the law is false; 0: at the start.
    pub broke_at: usize,
}

/// Two traces from one start on which a law is false.
#[derive(Clone, Debug)]
pub struct BrokenPair {
    /// As of a [`BrokenTrace`], for both.
    pub start: Start,
    pub seed: u64,
    pub prefix: Vec<Choice>,
    /// What makes the traces, side by side.
    pub turns: Vec<Turn>,
    /// The law's other parameters.
    pub others: Vec<(String, Value)>,
    /// The fewest turns after which the law is false; 0: at the start.
    pub broke_at: usize,
}

/// How a check ended, before it has its place in a report.
pub(crate) struct Ended {
    pub(crate) status: Status,
    pub(crate) diag: Option<Diag>,
    pub(crate) found: Option<Found>,
    /// What a check that passed saw, when digests were asked for.
    pub(crate) digest: Option<Digest>,
    /// The started tasks a test that passed left waiting without a word.
    pub(crate) pending: Vec<Pending>,
}

impl Ended {
    pub(crate) fn pass(digest: Option<Digest>) -> Self {
        Ended { status: Status::Pass, diag: None, found: None, digest, pending: Vec::new() }
    }

    pub(crate) fn leaving(self, pending: Vec<Pending>) -> Self {
        Ended { pending, ..self }
    }

    /// Failed or blocked, as the diagnostic says.
    pub(crate) fn stopped(d: Diag) -> Self {
        Ended { status: Status::of(&d), diag: Some(d), found: None, digest: None, pending: Vec::new() }
    }

    pub(crate) fn broken_by(d: Diag, found: Found) -> Self {
        Ended { found: Some(found), ..Ended::stopped(d) }
    }
}
