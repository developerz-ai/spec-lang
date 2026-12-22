//! What a test makes go wrong (card, Tests).

use crate::error::{Halt, Halted};
use crate::interp::Interp;
use crate::value::{Event, Value};
use spec_lang_diag::Diag;
use spec_lang_ir::EngineOp;
use spec_lang_syntax::Span;

/// How many of the next calls each fault hits. They are no part of a world, so a test that starts where another ended has
/// none.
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
            let what =
                format!("`{}({})`: a number from 0 to {}", op.symbol(), crate::display::show(self.prog, n), u32::MAX);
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

    /// A call to the outside that waits for its reply: `call` makes it, unless one of its ways is lost. `lost` is what it
    /// fails with then; a call without one always comes back.
    pub(crate) fn outside(
        &mut self,
        lost: Option<&str>,
        mut call: impl FnMut(&mut Self) -> Halted<Value>,
    ) -> Halted<Value> {
        let fate = self.fate(lost.is_some());
        let lost = || Err(Halt::fail(lost.unwrap_or("Unreachable")));
        match fate {
            Fate::Answered => call(self),
            Fate::RequestLost => lost(),
            Fate::ReplyLost => call(self).and_then(|_| lost()),
            Fate::Twice => {
                let first = call(self)?;
                call(self)?;
                Ok(first)
            }
            Fate::CutOff => call(self).and(Err(Halt::Crashed)),
        }
    }

    /// In a trace it is drawn for each call, out of eight; in a test it is what the test asked for.
    fn fate(&mut self, may_be_lost: bool) -> Fate {
        if self.machine.policy.outside {
            return match self.machine.picks.pick(8) {
                5 if may_be_lost => Fate::ReplyLost,
                6 if may_be_lost => Fate::RequestLost,
                7 if self.machine.policy.crash => Fate::CutOff,
                _ => Fate::Answered,
            };
        }
        if !may_be_lost {
            return Fate::Answered;
        }
        let Faults { drop_reply, drop_request, duplicate, .. } = &mut self.machine.faults;
        for (left, fate) in [(drop_request, Fate::RequestLost), (drop_reply, Fate::ReplyLost), (duplicate, Fate::Twice)]
        {
            if *left > 0 {
                *left -= 1;
                return fate;
            }
        }
        Fate::Answered
    }
}

/// What becomes of a call to the outside.
enum Fate {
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
