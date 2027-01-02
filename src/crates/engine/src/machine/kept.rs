//! The steps that a trace keeps, and when they hold too much ([`spec_lang_world::kept`]).

use crate::display;
use crate::error::Halted;
use crate::interp::Interp;
use crate::value::{Event, Source, Value};
use spec_lang_diag::{Diag, Limit, Severity};
use spec_lang_ir::RuleKind;
use spec_lang_world::kept::{self, Form, Holds, Kept, Made};
use std::rc::Rc;

impl Holds for Value {
    fn form(&self) -> Form<'_, Value> {
        match self {
            Value::Text(t) | Value::Url(t) | Value::Token(t) => Form::Bytes(t.as_bytes()),
            Value::Bytes(b) => Form::Bytes(b),
            Value::Tuple(of) | Value::Record(_, of) => Form::Parts(0, of),
            Value::Variant(_, tag, of) => Form::Parts(*tag, of),
            Value::Failure(f) => Form::Parts(0, &f.data),
            Value::List(xs) | Value::Array(xs) => Form::List(xs),
            Value::Set(xs) => Form::Set(xs),
            Value::Map(m) => Form::Map(&**m),
            Value::Unit
            | Value::Bool(_)
            | Value::Int(_)
            | Value::Word(..)
            | Value::Float(_)
            | Value::Dec(_)
            | Value::Time(_)
            | Value::Qty(..)
            | Value::Id(_)
            | Value::Date(_)
            | Value::Regex(_)
            | Value::Range(_)
            // No state, argument or reply is one of these.
            | Value::Group(_)
            | Value::Func(_)
            | Value::Event(_)
            | Value::World(_)
            | Value::Step(_)
            | Value::Trace(_) => Form::Small,
        }
    }

    fn share(&mut self, before: &Value) -> bool {
        match (self, before) {
            (Value::Tuple(now), Value::Tuple(was)) | (Value::Record(_, now), Value::Record(_, was)) => {
                kept::share_each(was, Rc::make_mut(now))
            }
            (Value::Variant(_, tag, now), Value::Variant(_, of, was)) => {
                kept::share_each(was, Rc::make_mut(now)) && tag == of
            }
            (Value::List(now), Value::List(was)) | (Value::Array(now), Value::Array(was)) => {
                now.share(was, kept::share)
            }
            (Value::Set(now), Value::Set(was)) => kept::share_set(was, now),
            (Value::Map(now), Value::Map(was)) => kept::share_map(&**was, Rc::make_mut(now)),
            _ => false,
        }
    }
}

impl Made<Value> for Event {
    type By = Source;

    fn by(&self) -> Source {
        self.source
    }

    fn args(&self) -> &[Value] {
        &self.args
    }
}

impl Interp<'_> {
    /// A trace starts here: from now on each step is noted, and what those hold is counted that one choice sets off. It may be `most` bytes.
    pub fn keeps_steps(&mut self, most: u64) {
        self.machine.log = Some(Vec::new());
        self.machine.owned = self.prog.owned_types().into_iter().collect();
        self.machine.kept = Kept::from(self.counted(), most);
    }

    /// What led here is no part of the trace, which starts now.
    pub fn starts_anew(&mut self) {
        self.machine.log = Some(Vec::new());
        self.machine.kept.anew(self.counted());
    }

    /// Somebody chooses what happens next.
    pub fn chooses(&mut self) {
        self.machine.kept.chooses();
    }

    /// Nobody chooses any more ([`Kept::only_watches`]).
    pub fn only_watches(&mut self) {
        self.machine.kept.only_watches();
    }

    /// [`Kept::is_watched_enough`].
    pub fn is_watched_enough(&self) -> bool {
        self.machine.kept.is_watched_enough()
    }

    /// What is counted of a world: its states, and what is owned.
    fn counted(&self) -> Vec<Value> {
        self.world.states.iter().cloned().chain(self.ledgers()).collect()
    }

    /// The owned values of each type of which there may be one.
    fn ledgers(&self) -> impl Iterator<Item = Value> {
        self.machine.owned.iter().map(|ty| Value::List(self.world.live.get(ty).cloned().unwrap_or_default()))
    }

    /// One more step of the trace, which left the world that is there now.
    pub(super) fn keeps(&mut self, event: &Event, reply: &Value) {
        if self.machine.log.is_none() {
            return;
        }
        let is_known = match event.source {
            Source::Rule(r) => self.prog.rule(r).kind == RuleKind::Task || self.prog.rule(r).idempotent.is_some(),
            Source::Deadline { .. } => false,
        };
        let mut ledgers: Vec<Value> = self.ledgers().collect();
        self.machine.kept.step(event, reply, is_known, self.world.states.iter_mut().chain(&mut ledgers));
        for (ty, ledger) in self.machine.owned.iter().zip(ledgers) {
            if let Value::List(owned) = ledger
                && self.world.live.get(ty).is_some_and(|live| !live.is_same(&owned))
            {
                Rc::make_mut(&mut self.world.live).insert(*ty, owned);
            }
        }
    }

    /// What `event` says is called from outside, or falls due.
    pub(super) fn begins(&mut self, event: impl FnOnce() -> Event) {
        if self.machine.log.is_some() {
            self.machine.kept.begins(event());
        }
    }

    /// Whether the steps since the last choice leave room for another.
    pub fn steps_fit(&self) -> Halted<()> {
        if !self.machine.kept.is_too_much() {
            return Ok(());
        }
        let state = |n: usize| match self.prog.states.get(n) {
            Some(s) => self.prog.qualified(&s.info),
            None => {
                let owned = self.machine.owned.get(n - self.prog.states.len());
                owned.map_or_else(String::new, |ty| format!("live({})", self.prog.qualified(&self.prog.ty(*ty).info)))
            }
        };
        let much = self.machine.kept.too_much(|e| display::call(self.prog, e), state);
        let at = much.by.map(|e| match e.source {
            Source::Rule(r) => self.prog.rule(r).info.name_span,
            Source::Deadline { flow, .. } => self.prog.flow(flow).info.name_span,
        });
        let d = Diag::new(Severity::Error, "E-RUNTIME", much.says).with_note(much.helps).with_limit(Limit::Kept);
        Err(at.into_iter().fold(d, Diag::with_span).into())
    }
}
