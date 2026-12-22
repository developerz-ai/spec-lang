//! Events, and what waits to run: a listener or a task starts after the rule that asked for it committed (card, Rules
//! and effects).

use crate::error::{Halt, Halted};
use crate::eval::Env;
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_ir::{Args, EventId, RuleId};
use spec_lang_syntax::Span;

impl Interp<'_> {
    /// `placed.emit(order)`: its listeners run once this rule has committed.
    pub(crate) fn emit(&mut self, _env: &mut Env, _event: EventId, _args: &Args, span: Span) -> Halted<Value> {
        Err(Halt::unsupported(span, "`emit`"))
    }

    /// `ship.start(order)`: the task runs once this rule has committed.
    pub(crate) fn start(&mut self, _env: &mut Env, _task: RuleId, _args: &Args, span: Span) -> Halted<Value> {
        Err(Halt::unsupported(span, "`start`"))
    }
}
