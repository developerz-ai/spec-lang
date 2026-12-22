//! What happens around and between calls: who may call, what a second call gets, what runs later.
//!
//! | Module | Holds |
//! |---|---|
//! | `access` | `@access` |
//! | `clock` | the time, and what falls due |
//! | [`faults`] | what a test makes go wrong |
//! | `flow` | which moves a flow allows |
//! | `live` | `eventually` and `within` |
//! | [`policy`] | which of the possible next things happen |
//! | [`preempt`] | another rule in the middle of this one |
//! | `queue` | events, and what waits to run |
//! | `random` | fresh identities, tokens and numbers |
//! | `replay` | `@idempotent` |
//! | `task` | tasks |

mod access;
mod clock;
pub mod faults;
mod flow;
mod live;
pub mod policy;
pub mod preempt;
mod queue;
mod random;
mod replay;
mod task;

use crate::value::{Event, Value};
use crate::world::{RunKey, StepPath, World};
use faults::Faults;
use policy::Policy;
use preempt::Preempt;
use spec_lang_ir::{FlowId, HandlerId, PretendId, RuleId};
use std::collections::{BTreeMap, BTreeSet};

/// What an interpreter knows of the run beside its world: none of it is committed or rolled back.
#[derive(Clone, Debug, Default)]
pub struct Machine {
    /// The pretend that answers for each handler: its own, or the one a test put in its place.
    pub installed: BTreeMap<HandlerId, Installed>,
    pub faults: Faults,
    pub frame: Frame,
    pub policy: Policy,
    pub preempt: Option<Preempt>,
    /// Every commit, refusal and deadline, when somebody listens.
    pub log: Option<Vec<StepRecord>>,
    /// The edges of flows that were taken, by their place in the flow.
    pub edges: BTreeSet<(FlowId, u32)>,
}

impl Machine {
    /// For an interpreter that goes on from this one's world: it has the same pretends and is at the start of a run.
    pub(crate) fn fork(&self) -> Machine {
        Machine { installed: self.installed.clone(), ..Machine::default() }
    }
}

/// `@given(Pretend(config))`.
#[derive(Clone, Debug)]
pub struct Installed {
    pub pretend: PretendId,
    pub config: Vec<Value>,
}

/// Who evaluates: what an operation may do depends on it.
#[derive(Clone, Debug, Default)]
pub enum Frame {
    /// The body of a test.
    #[default]
    Outside,
    Rule(RuleId),
    Task(Box<TaskFrame>),
    /// A law, a claim, a clause of `@access` or `@guard`, a `fn` called from outside.
    Read,
}

/// Where in a run of a task evaluation is.
#[derive(Clone, Debug)]
pub struct TaskFrame {
    pub key: RunKey,
    pub path: StepPath,
    /// A step was done for the first time: the next new one is a later choice.
    pub fresh: bool,
}

/// One line of [`Machine::log`].
#[derive(Clone, Debug)]
pub struct StepRecord {
    pub event: Event,
    pub reply: Value,
    pub at: i128,
    pub before: World,
    pub after: World,
}
