//! What happens around and between calls: who may call, what a second call gets, what runs later.
//!
//! | Module | Holds |
//! |---|---|
//! | `access` | `@access` |
//! | [`clock`] | the time, and what falls due |
//! | `commit` | a rule that was called from outside |
//! | [`faults`] | what a test makes go wrong |
//! | `flow` | which moves a flow allows |
//! | `follows` | all that follows one call |
//! | `kept` | the steps that a trace keeps |
//! | `live` | `eventually` and `within` |
//! | [`policy`] | which of the possible next things happen |
//! | [`preempt`] | another rule in the middle of this one |
//! | `queue` | events, and what waits to run |
//! | `random` | fresh identities, tokens and numbers |
//! | `replay` | `@idempotent` |
//! | `rows` | `@access` on a state |
//! | `still` | timers that find nothing to do |
//! | `task` | tasks |
//! | `wait` | `all` and `race` |

mod access;
pub mod answering;
pub mod clock;
mod commit;
pub mod faults;
mod flow;
mod follows;
mod kept;
mod live;
pub mod policy;
pub mod preempt;
mod queue;
mod random;
mod replay;
mod rows;
pub(crate) mod still;
mod task;
mod wait;

use crate::value::{Event, Failure, Source, Value};
use crate::world::{FlowPlace, RunKey, World};
use clock::Tie;
use faults::{Faults, Wrong};
use policy::Policy;
use preempt::Preempt;
use spec_lang_ir::{DeclRef, FlowId, HandlerId, OK_TAG, Over, PretendId, RowOp, RuleId, StateId, TypeId};
use spec_lang_syntax::Span;
use spec_lang_world::choice::Picks;
use spec_lang_world::kept::Kept;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use still::{Readings, Still};
pub use task::TaskFrame;

/// What an interpreter knows of the run beside its world: none of it is committed or rolled back.
#[derive(Clone, Debug, Default)]
pub struct Machine {
    /// The pretend that answers for each handler: its own, or the one a test put in its place.
    pub installed: BTreeMap<HandlerId, Installed>,
    pub faults: Faults,
    pub frame: Frame,
    pub policy: Policy,
    /// Which of several things that wait runs first.
    pub picks: Picks,
    pub preempt: Option<Preempt>,
    /// Every commit, refusal and deadline, when somebody listens.
    pub log: Option<Vec<StepRecord>>,
    /// What the steps of the trace hold, those that somebody took out of `log` too.
    pub(crate) kept: Kept<Value, Event, Source>,
    /// The types whose owned values `kept` counts, behind the states.
    pub(crate) owned: Vec<TypeId>,
    /// What a rule that is called from outside calls itself, when somebody listens.
    pub within: Option<Within>,
    /// The deliveries whose listener refused. Nobody waits for its reply, so a test that fails says so.
    pub refused: Vec<(Event, Rc<Failure>)>,
    /// What was due together in a trace, for the text of a counterexample.
    pub ties: Vec<Tie>,
    /// The calls to the outside that went wrong in a trace, for the same.
    pub wrong: Vec<Wrong>,
    /// Of each call to the outside so far whether it can be lost, where what goes wrong is planned.
    pub outside: Vec<bool>,
    /// The run whose end a call of the test waits for, and that end once it is there.
    pub(crate) awaited: Option<(RunKey, Option<task::End>)>,
    /// What `@within` says of the attempt under way, once it is past its time.
    pub(crate) over: Option<Over>,
    /// The last call that was refused, and by what: the failure says it only to who may know.
    pub(crate) refusal: Option<Refusal>,
    /// What the call that ended last left in the places it was lent, in the order of its `mut` parameters.
    pub(crate) left: Vec<Value>,
    /// The arguments of the call under way, once its defaults are known.
    pub(crate) bound: Option<Vec<Value>>,
    /// The last call from outside stopped because its own `@pre` did not hold: one that its caller may not make.
    pub unowed: bool,
    /// The edges of flows that were taken, by their place in the flow.
    pub edges: BTreeSet<(FlowId, u32)>,
    /// The moves that the caller of the rule under way was asked about before it ran: a place, and what it held.
    pub(crate) asked: Vec<(FlowPlace, u32)>,
    /// Who calls: the `by` of the innermost call under way that has one. `None`: nobody, as for a timer.
    pub(crate) caller: Option<Value>,
    /// Of each state that the `fn` under way sees a part of, for whom it answers, the whole.
    pub(crate) whole: Vec<(StateId, Value)>,
    /// How the rule of a timer reads the clock, while it runs.
    pub(crate) readings: Option<Readings>,
    /// The rules of timers that found nothing to do when they last rang.
    pub(crate) still: BTreeMap<RuleId, Still>,
}

impl Machine {
    /// For an interpreter that goes on from this one's world: it has the same pretends, the same is still to go wrong,
    /// and it is at the start of a run.
    pub(crate) fn fork(&self) -> Machine {
        Machine { installed: self.installed.clone(), faults: self.faults, ..Machine::default() }
    }
}

/// Why a call was refused, for whoever reads the report of a test. No value of the program holds it.
#[derive(Clone, Debug)]
pub(crate) struct Refusal {
    pub(crate) failure: Rc<Failure>,
    /// The rule that refused, or the `fn`.
    pub(crate) of: DeclRef,
    pub(crate) by: RefusedBy,
    /// What the condition of the clause failed with: it did not come to be false.
    pub(crate) failed: Option<Rc<Failure>>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum RefusedBy {
    /// A clause of this note.
    Clause { note: &'static str, at: Span },
    /// Who may take this edge, by its place in the flow.
    Edge { flow: FlowId, edge: u32 },
    /// The flow has no such edge for the rule.
    Move { flow: FlowId, from: u32, to: u32 },
    /// No clause of the state lets the caller do this with a row.
    Row { state: StateId, op: RowOp },
}

/// The calls that a rule makes which is called from outside, in their order; not those that these make, whoever they are.
#[derive(Clone, Debug, Default)]
pub struct Within {
    /// How many calls are under way, one in another.
    pub depth: u32,
    pub calls: Vec<Event>,
}

/// `@given(Pretend(config))`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Installed {
    pub pretend: PretendId,
    pub config: Vec<Value>,
    /// What it held when it began.
    pub begins: Vec<Value>,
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

/// One line of [`Machine::log`].
#[derive(Clone, Debug)]
pub struct StepRecord {
    pub event: Event,
    pub reply: Value,
    pub at: i128,
    pub before: World,
    pub after: World,
}

impl StepRecord {
    /// It was no refusal and changed no state.
    fn is_nothing(&self) -> bool {
        matches!(self.reply, Value::Variant(_, OK_TAG, _)) && self.before == self.after
    }
}
