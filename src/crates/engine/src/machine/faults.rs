//! What a test makes go wrong (card, Tests).

use super::policy::Outside;
use crate::display::show_param;
use crate::error::{Halt, Halted};
use crate::interp::Interp;
use crate::value::{Event, Value};
use spec_lang_diag::Diag;
use spec_lang_ir::{Effect, EngineOp, HandlerOp};
use spec_lang_syntax::Span;

/// How many of the next calls each fault hits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Faults {
    /// The call is made and its reply is lost.
    pub drop_reply: u32,
    /// The call is not made.
    pub drop_request: u32,
    /// The call is made twice.
    pub duplicate: u32,
    /// The commit meets another one.
    pub conflict: u32,
}

impl Interp<'_> {
    /// `net.drop(n, leg)`, `net.duplicate(n)`, `store.conflict(n)`, `crash()`.
    pub(crate) fn fault(&mut self, op: EngineOp, args: Vec<Value>, span: Span) -> Halted<Value> {
        let faults = &mut self.machine.faults;
        let (hits, n) = match (op, args.as_slice()) {
            // Every step before it has settled, so there is nothing for it to stop.
            (EngineOp::Crash, _) => return Ok(Value::Unit),
            (EngineOp::StoreConflict, [n]) => (&mut faults.conflict, n),
            (EngineOp::NetDuplicate, [n]) => (&mut faults.duplicate, n),
            // `type Leg = reply | request;`
            (EngineOp::NetDrop, [n, Value::Variant(_, 0, _)]) => (&mut faults.drop_reply, n),
            (EngineOp::NetDrop, [n, _]) => (&mut faults.drop_request, n),
            _ => return Err(Halt::unsupported(span, format!("`{}`", op.symbol()))),
        };
        let more = if let Value::Int(n) = n { u32::try_from(*n).ok() } else { None };
        let more = more.ok_or_else(|| {
            let what = format!("`{}` takes a number from 0 to {}", op.symbol(), u32::MAX);
            Diag::error("E-CLAIM", span, what)
        })?;
        *hits = hits.saturating_add(more);
        Ok(Value::Unit)
    }

    /// The process stops and starts again. No run keeps more than its journal between its turns, so nothing is lost; a
    /// trace shows it all the same.
    pub fn crash(&mut self) -> Halted<()> {
        let world = self.world.clone();
        self.note_step(Event::call(self.prog.core.ids.crash, Vec::new()), &Ok(Value::Unit), world);
        Ok(())
    }

    /// A call to the outside that waits for its reply: `op` with `args`, unless one of its ways is lost. An operation
    /// without `@fails` always comes back.
    pub(crate) fn outside(&mut self, e: Effect, op: &HandlerOp, args: Vec<Value>, span: Span) -> Halted<Value> {
        let fate = self.fate(op.fails.is_some());
        if fate != Fate::Answered && self.machine.log.is_some() {
            let params = op.params.iter().flatten();
            let args: Vec<String> = params.zip(&args).map(|(p, v)| show_param(self.prog, p, v)).collect();
            let call = format!("{}({})", self.prog.effect_name(e), args.join(", "));
            self.machine.wrong.push(Wrong { call, fate });
        }
        let lost = || Err(Halt::fail(op.fails.as_deref().unwrap_or("Unreachable")));
        match fate {
            Fate::Answered => self.pretend(e, args, span),
            Fate::RequestLost => lost(),
            Fate::ReplyLost => self.pretend(e, args, span).and_then(|_| lost()),
            Fate::Twice => {
                let first = self.pretend(e, args.clone(), span)?;
                self.pretend(e, args, span)?;
                Ok(first)
            }
            Fate::CutOff => self.pretend(e, args, span).and(Err(Halt::Crashed)),
        }
    }

    /// What a test asked for comes first, also in a trace that starts where the test ended. Then it is planned in a trace,
    /// or drawn for each call, out of eight.
    fn fate(&mut self, may_be_lost: bool) -> Fate {
        if let Outside::Planned(_) = self.machine.policy.outside {
            self.machine.outside.push(may_be_lost);
        }
        if may_be_lost && let Some(fate) = self.machine.faults.next() {
            return fate;
        }
        match self.machine.policy.outside {
            Outside::Drawn => match self.machine.picks.pick(8) {
                5 if may_be_lost => Fate::ReplyLost,
                6 if may_be_lost => Fate::RequestLost,
                7 if self.machine.policy.crash => Fate::CutOff,
                _ => Fate::Answered,
            },
            Outside::Planned(plan) => {
                let n = self.machine.outside.len() - 1;
                let is_hit = n == plan.from || plan.on && n > plan.from;
                let is_possible = may_be_lost || plan.fate == Fate::CutOff;
                if is_hit && is_possible { plan.fate } else { Fate::Answered }
            }
            Outside::AsAsked => Fate::Answered,
        }
    }
}

impl Faults {
    /// What the next call that can be lost meets.
    fn next(&mut self) -> Option<Fate> {
        let Faults { drop_reply, drop_request, duplicate, .. } = self;
        let all = [(drop_request, Fate::RequestLost), (drop_reply, Fate::ReplyLost), (duplicate, Fate::Twice)];
        let (left, fate) = all.into_iter().find(|(left, _)| **left > 0)?;
        *left -= 1;
        Some(fate)
    }
}

/// What becomes of a call to the outside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    Answered,
    /// It is made twice, and the first reply counts.
    Twice,
    /// It is not made.
    RequestLost,
    /// It is made, and nobody hears the reply.
    ReplyLost,
    /// It is made, and the caller stops before it has written the reply down.
    CutOff,
}

/// Which calls to the outside go wrong, counted from the first one of the trace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Planned {
    pub from: usize,
    /// And every one after it.
    pub on: bool,
    pub fate: Fate,
}

impl Planned {
    /// Every call is answered.
    pub const NOTHING: Planned = Planned { from: 0, on: false, fate: Fate::Answered };
}

/// A call to the outside that went wrong, for the text of a counterexample.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wrong {
    /// `post.send(4)`.
    pub call: String,
    pub fate: Fate,
}
