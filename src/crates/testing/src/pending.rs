//! What a test leaves behind: a started task that sleeps until its next try when the test ends. That is a normal end, and
//! the test shows nothing of what becomes of the task, so somebody has to say it.

use spec_lang_engine::display::show;
use spec_lang_engine::world::{Run, RunState};
use spec_lang_engine::{Value, World};
use spec_lang_ir::visit::walk_block;
use spec_lang_ir::{Callee, EngineOp, ExprKind, Program, TestId};
use spec_lang_world::parallel::Tally;

/// A started task that waits when a test ends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pending {
    /// Its path.
    pub task: String,
    /// The step of the test that started it, by its number among the statements of the body.
    pub step: u32,
    /// Which try comes next.
    pub tries: u32,
    /// When it comes, in nanoseconds since the world began.
    pub due: i128,
    /// When the test ended.
    pub end: i128,
}

impl Pending {
    /// When it comes and when the test ended, as the language writes a time: `5s`, `0s`.
    pub fn times(&self, p: &Program) -> [String; 2] {
        [self.due, self.end].map(|t| show(p, &Value::Time(t)))
    }
}

/// Of the runs of a property, those of the first that leaves any.
#[derive(Debug, Default)]
pub(crate) struct FirstPending(pub(crate) Vec<Pending>);

impl Tally for FirstPending {
    fn add(&mut self, later: Self) {
        if self.0.is_empty() {
            *self = later;
        }
    }
}

/// How many starts there were before the body of a test, and after each of its steps.
#[derive(Debug, Default)]
pub(crate) struct Starts {
    pub(crate) before: u64,
    pub(crate) after: Vec<u64>,
}

/// What the steps of `t` started that still waits in the world they led to. Empty when the test asks about its tasks:
/// then it says itself what it takes for right. What a `@given` parent started is the parent's to say.
pub(crate) fn pending(p: &Program, t: TestId, starts: &Starts, end: &World) -> Vec<Pending> {
    // One that waits for a run that it called has nothing of its own to come: that run is here.
    let waits = |r: &Run| matches!(r.state, RunState::Live) && r.waits_for.is_empty();
    let runs = end.flight.runs.iter().filter(|(_, r)| waits(r) && r.seq >= starts.before);
    let mut left: Vec<(u64, Pending)> = runs
        .map(|(key, run)| {
            let step = starts.after.iter().take_while(|n| **n <= run.seq).count();
            let (task, step) = (p.qualified(&p.rule(key.task).info), u32::try_from(step).unwrap_or(u32::MAX));
            let due = run.due.unwrap_or(end.now);
            (run.seq, Pending { task, step, tries: run.tries, due, end: end.now })
        })
        .collect();
    if left.is_empty() || asks(p, t) {
        return Vec::new();
    }
    left.sort_by_key(|(seq, _)| *seq);
    left.into_iter().map(|(_, one)| one).collect()
}

/// Whether the test says `tasks.drain()` or reads something of `tasks`.
fn asks(p: &Program, t: TestId) -> bool {
    let mut asks = false;
    walk_block(p, &p.test(t).body, &mut |e| {
        if let ExprKind::Call { callee: Callee::Effect(op), .. } | ExprKind::EffectRead(op) = &e.kind {
            let op = p.effect_op(*op).and_then(|o| o.native);
            asks |= matches!(op, Some(EngineOp::TasksDrain | EngineOp::TasksDead));
        }
    });
    asks
}
