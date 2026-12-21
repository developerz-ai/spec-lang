//! How one check ended, and what broke a generated one: shrunk, and as
//! values, for a tool that shows the case where a report prints it.

use crate::report::{CheckResult, Status};
use spec_lang_diag::Diag;
use spec_lang_engine::{Event, Value, World};
use spec_lang_world::Digest;
use std::rc::Rc;

/// A check, and the counterexample that broke it.
#[derive(Clone, Debug)]
pub struct Judged {
    pub check: CheckResult,
    pub counterexample: Option<Counterexample>,
}

/// The smallest case found that breaks a property or a law.
#[derive(Clone, Debug)]
pub enum Counterexample {
    /// The arguments of a property, in parameter order.
    Args(Vec<Value>),
    /// The trace of a law.
    Trace(BrokenTrace),
}

/// A trace on which a law is false.
#[derive(Clone, Debug)]
pub struct BrokenTrace {
    /// The random lawful world it starts from; `None`: the initial world.
    pub start: Option<World>,
    /// Calls that lead to the start of the trace. The law does not see them.
    pub prefix: Vec<Rc<Event>>,
    /// The calls of the trace.
    pub steps: Vec<Rc<Event>>,
    /// The law's other parameters.
    pub others: Vec<(String, Value)>,
    /// The fewest steps after which the law is false; 0: at the start.
    pub broke_at: usize,
}

/// How a check ended, before it has its place in a report.
pub(crate) struct Ended {
    pub(crate) status: Status,
    pub(crate) diag: Option<Diag>,
    pub(crate) counterexample: Option<Counterexample>,
    /// What a check that passed saw, when digests were asked for.
    pub(crate) digest: Option<Digest>,
}

impl Ended {
    pub(crate) fn pass(digest: Option<Digest>) -> Self {
        Ended { status: Status::Pass, diag: None, counterexample: None, digest }
    }

    pub(crate) fn stopped(status: Status, d: Diag) -> Self {
        Ended { status, diag: Some(d), counterexample: None, digest: None }
    }

    pub(crate) fn broken_by(d: Diag, c: Counterexample) -> Self {
        Ended { status: Status::Fail, diag: Some(d), counterexample: Some(c), digest: None }
    }
}
