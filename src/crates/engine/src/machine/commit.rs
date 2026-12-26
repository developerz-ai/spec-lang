//! A rule that nobody called from inside another: all it did stays, or nothing, and then whoever waits for it may run.

use super::{Frame, StepRecord};
use crate::error::{Halt, Halted};
use crate::interp::{Interp, Outcome};
use crate::value::{Event, Value};
use crate::world::World;
use spec_lang_ir::{ERR_TAG, OK_TAG, RuleId, RuleKind, TyArg};
use std::rc::Rc;

/// How often a commit may lose before the store gives up on it: the card's "retry bound".
const CONFLICT_BOUND: u32 = 5;

impl Interp<'_> {
    /// `r(args)` in a body. A rule's call joins its commit; a test's is a commit of its own, and all it caused has
    /// happened before the test goes on.
    pub fn rule_called(&mut self, r: RuleId, targs: &[TyArg], args: Vec<Option<Value>>) -> Halted<Value> {
        match self.machine.frame {
            Frame::Rule(_) | Frame::Read => self.call_rule(r, targs, args),
            // It commits nothing, so it loses to nobody.
            Frame::Outside if r == self.prog.core.ids.crash => self.crash().map(|()| Value::Unit),
            Frame::Outside if self.prog.rule(r).kind == RuleKind::Task => {
                let gave = self.direct(r, args);
                // What the steps of a failed attempt committed stays, and what they caused happens.
                self.settle()?;
                gave
            }
            Frame::Outside => {
                let reply = self.commit(r, targs, args)?;
                let left = self.take_left();
                self.settle()?;
                self.machine.left = left;
                Ok(reply)
            }
            Frame::Task(_) => match self.prog.rule(r).kind {
                RuleKind::Rule => self.step_of_task(|it| it.commit(r, targs, args)),
                RuleKind::Task if self.prog.rule(r).has_own_run() => self.call_run(r, args),
                RuleKind::Task => self.inline(r, args),
            },
        }
    }

    /// What the rule called last left in the places it was lent, in the order of its `mut` parameters.
    pub fn take_left(&mut self) -> Vec<Value> {
        std::mem::take(&mut self.machine.left)
    }

    /// One step of a trace: the call and nothing it causes. A task is started.
    pub fn step(&mut self, r: RuleId, args: Vec<Value>) -> Halted<Outcome> {
        self.begins(|| Event::call(r, args.clone()));
        let args = args.into_iter().map(Some).collect();
        let made = match self.prog.rule(r).kind {
            RuleKind::Rule => self.outcome_of(r, args),
            RuleKind::Task => self.begun(r, args),
        };
        if self.machine.unowed {
            self.machine.kept.begins_not();
        }
        made
    }

    /// A start from outside, with a refusal as an answer.
    pub(super) fn begun(&mut self, r: RuleId, args: Vec<Option<Value>>) -> Halted<Outcome> {
        match self.begin(r, args) {
            Ok(()) => Ok(Outcome::Ok(Value::Unit)),
            Err(Halt::Fail(f)) => Ok(Outcome::Refused(f)),
            Err(h) => Err(h),
        }
    }

    /// [`Self::commit`], with a refusal as an answer.
    pub(super) fn outcome_of(&mut self, r: RuleId, args: Vec<Option<Value>>) -> Halted<Outcome> {
        match self.commit(r, &[], args) {
            Ok(v) => Ok(Outcome::Ok(v)),
            Err(Halt::Fail(f)) => Ok(Outcome::Refused(f)),
            Err(h) => Err(h),
        }
    }

    fn commit(&mut self, r: RuleId, targs: &[TyArg], args: Vec<Option<Value>>) -> Halted<Value> {
        let before = self.machine.log.is_some().then(|| self.world.clone());
        let frame = std::mem::replace(&mut self.machine.frame, Frame::Rule(r));
        self.machine.bound = None;
        self.machine.unowed = false;
        let result = self.ordered(|it| it.call_rule(r, targs, args.clone()));
        self.machine.frame = frame;
        if self.world.flight.queue.last_commit() == Some(self.world.flight.commits) {
            Rc::make_mut(&mut self.world.flight).commits += 1;
        }
        self.note_call(r, &result, before);
        result
    }

    /// The call, run again from its arguments each time its commit loses to another one (`store.conflict`). A call that
    /// is refused commits nothing, so it loses nothing.
    pub(super) fn ordered(&mut self, mut call: impl FnMut(&mut Self) -> Halted<Value>) -> Halted<Value> {
        for _ in 0..CONFLICT_BOUND {
            if self.machine.faults.conflict == 0 {
                return call(self);
            }
            let (world, handlers) = (self.world.clone(), self.handlers.clone());
            let reply = call(self)?;
            if self.machine.faults.conflict == 0 {
                return Ok(reply);
            }
            self.machine.faults.conflict -= 1;
            (self.world, self.handlers) = (world, handlers);
        }
        Err(Halt::fail("Contended"))
    }

    /// `Ok(v)` or `Err(e)`; `None` of a run that stopped.
    pub(crate) fn reply(&self, result: &Halted<Value>) -> Option<Value> {
        let (tag, v) = match result {
            Ok(v) => (OK_TAG, v.clone()),
            Err(Halt::Fail(f)) => (ERR_TAG, Value::Failure(f.clone())),
            Err(_) => return None,
        };
        Some(Value::Variant(self.prog.result_type, tag, Rc::new([v])))
    }

    /// The step that a call of `r` was. One whose argument failed is no call, and a default is an argument: then there is
    /// nothing that it was called with.
    pub(super) fn note_call(&mut self, r: RuleId, result: &Halted<Value>, before: Option<World>) {
        if let (Some(before), Some(args)) = (before, self.machine.bound.take()) {
            self.note_step(Event::call(r, args), result, before);
        }
    }

    /// Note a commit or a refusal for whoever listens. A run that stopped is neither.
    pub(super) fn note_step(&mut self, event: Event, result: &Halted<Value>, before: World) {
        let Some(reply) = self.reply(result) else { return };
        self.keeps(&event, &reply);
        let step = StepRecord { event, reply, at: self.world.now, before, after: self.world.clone() };
        if let Some(log) = &mut self.machine.log {
            log.push(step);
        }
    }
}
