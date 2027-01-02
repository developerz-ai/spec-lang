//! The steps that a trace keeps, and when they hold too much ([`spec_lang_world::kept`]).

use super::machine::{Halted, Machine};
use super::show::show;
use super::value::{Event, Value};
use crate::program::{Lir, State, StateRole};
use spec_lang_diag::{Diag, Limit, Severity};
use spec_lang_ir::{RuleId, RuleKind};
use spec_lang_world::kept::{self, Form, Holds, Kept, Made};
use std::rc::Rc;

impl Holds for Value<'_> {
    fn form(&self) -> Form<'_, Self> {
        match self {
            Value::Text(t) | Value::Url(t) | Value::Token(t) => Form::Bytes(t.as_bytes()),
            Value::Bytes(b) => Form::Bytes(b),
            Value::Tuple(of) | Value::Record(_, of) => Form::Parts(0, of),
            Value::Variant(_, tag, of) => Form::Parts(*tag, of),
            Value::Failure(f) => Form::Parts(0, &f.data),
            Value::List(xs) => Form::List(&**xs),
            Value::Set(xs) => Form::Set(xs),
            Value::Map(m) => Form::Map(m),
            Value::Unit
            | Value::Bool(_)
            | Value::Int(_)
            | Value::Time(_)
            | Value::Decimal(..)
            | Value::Exact(_)
            | Value::Float(_)
            | Value::Word(..)
            | Value::Qty(..)
            | Value::Id(_)
            | Value::Date(_)
            | Value::Regex(_)
            | Value::Range(_)
            // No state, argument or reply is one of these.
            | Value::Func(_)
            | Value::Event(_)
            | Value::World(_)
            | Value::Step(_)
            | Value::Trace(_) => Form::Small,
        }
    }

    fn share(&mut self, before: &Self) -> bool {
        match (self, before) {
            (Value::Tuple(now), Value::Tuple(was)) | (Value::Record(_, now), Value::Record(_, was)) => {
                kept::share_each(was, Rc::make_mut(now).as_mut_slice())
            }
            (Value::Variant(_, tag, now), Value::Variant(_, of, was)) => {
                kept::share_each(was, Rc::make_mut(now).as_mut_slice()) && tag == of
            }
            (Value::List(now), Value::List(was)) => kept::share_each(was, Rc::make_mut(now).as_mut_slice()),
            (Value::Set(now), Value::Set(was)) => kept::share_set(was, now),
            (Value::Map(now), Value::Map(was)) => kept::share_map(was, now),
            _ => false,
        }
    }
}

impl<'l> Made<Value<'l>> for Rc<Event<'l>> {
    type By = RuleId;

    fn by(&self) -> RuleId {
        self.rule
    }

    fn args(&self) -> &[Value<'l>] {
        &self.args
    }
}

/// What is counted of a world: the states that a program declares, and what is owned.
fn counted<'a, 'l, V>(lir: &'l Lir, of: impl IntoIterator<Item = V> + 'a) -> impl Iterator<Item = (&'l State, V)> + 'a
where
    'l: 'a,
{
    lir.states.iter().zip(of).filter(|(state, _)| matches!(state.role, StateRole::Program | StateRole::Ledger(_)))
}

impl<'l> Machine<'l> {
    /// A trace starts here: from now on it is counted what those of its steps hold that one choice sets off. It may be `most` bytes.
    pub(super) fn keeps_steps(&mut self, most: u64) {
        let states = counted(self.lir, &self.world).map(|(_, v)| v.clone()).collect();
        // Of a rule with a key the reply is kept by the one that calls it for the first time.
        let first = self.lir.rules.iter().filter_map(|r| r.first_of);
        let tasks = (0..).map(RuleId).zip(&self.lir.rules).filter(|(_, r)| r.kind == RuleKind::Task).map(|(id, _)| id);
        self.around.known = first.chain(tasks).collect();
        self.around.kept = Kept::from(states, most);
    }

    /// Somebody chooses what happens next.
    pub(super) fn chooses(&mut self) {
        self.around.kept.chooses();
    }

    /// Nobody chooses any more ([`Kept::only_watches`]).
    pub(super) fn only_watches(&mut self) {
        self.around.kept.only_watches();
    }

    /// [`Kept::is_watched_enough`].
    pub(super) fn is_watched_enough(&self) -> bool {
        self.around.kept.is_watched_enough()
    }

    /// One more step of the trace, which left the world that is there now.
    pub(super) fn keeps(&mut self, event: &Rc<Event<'l>>, reply: &Value<'l>) {
        let is_known = self.around.known.contains(&event.rule);
        let states = counted(self.lir, &mut self.world).map(|(_, v)| v);
        self.around.kept.step(event, reply, is_known, states);
    }

    /// What this says is called from outside, or falls due.
    pub(super) fn begins(&mut self, rule: RuleId, args: &[Value<'l>]) {
        if self.around.traced.is_some() {
            let rule = self.lir.rule(rule).on_behalf.unwrap_or(rule);
            self.around.kept.begins(Rc::new(Event { rule, args: args.to_vec() }));
        }
    }

    /// Whether the steps since the last choice leave room for another.
    pub(super) fn steps_fit(&self) -> Halted<'l, ()> {
        if !self.around.kept.is_too_much() {
            return Ok(());
        }
        let call = |e: &Rc<Event<'l>>| show(self.lir, &Value::Event(e.clone()));
        let state =
            |n| counted(self.lir, &self.world).nth(n).map_or_else(String::new, |(s, _)| s.info.qualified.clone());
        let much = self.around.kept.too_much(call, state);
        let at = much.by.map(|e| self.lir.rule(e.rule).info.span);
        let d = Diag::new(Severity::Error, "E-RUNTIME", much.says).with_note(much.helps).with_limit(Limit::Kept);
        Err(at.into_iter().fold(d, Diag::with_span).into())
    }
}
