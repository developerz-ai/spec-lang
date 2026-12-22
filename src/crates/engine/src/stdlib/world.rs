//! What a law and a test read of a run: worlds, events, steps, traces.

use crate::error::Halted;
use crate::eval::runtime;
use crate::interp::Interp;
use crate::value::{Event, Snapshot, Step, Trace, Value};
use spec_lang_diag::Diag;
use spec_lang_ir::{Expr, StateId};
use spec_lang_syntax::Span;

impl Interp<'_> {
    /// The value of `s` in `w`.
    pub(crate) fn state_of(&self, w: &Snapshot, s: StateId, span: Span) -> Halted<Value> {
        w.world.states.get(s.index()).cloned().ok_or_else(|| runtime(span, "a world without this state"))
    }

    /// `v`, which `recv` gave; the one state of its module, where a world stands for that.
    pub(crate) fn stands_for(&self, recv: &Expr, v: Value) -> Value {
        let only = if let Value::World(w) = &v {
            self.typed.only_state(recv).and_then(|s| w.world.states.get(s.index()).cloned())
        } else {
            None
        };
        only.unwrap_or(v)
    }

    pub(super) fn world_prop(&self, w: &Snapshot, name: &str, span: Span) -> Halted<Option<Value>> {
        let ids: Vec<usize> =
            self.prog.states.iter().enumerate().filter(|(_, s)| s.info.name == name).map(|(i, _)| i).collect();
        Ok(match ids.as_slice() {
            [i] => w.world.states.get(*i).cloned(),
            [] => None,
            _ => return Err(runtime(span, format!("several modules have a state `{name}`"))),
        })
    }

    pub(super) fn event_prop(&self, e: &Event, name: &str, span: Span) -> Halted<Option<Value>> {
        let params = e.rule().map_or(&[][..], |r| &self.prog.rule(r).params);
        Ok(match params.iter().position(|p| p.name == name) {
            Some(i) => e.args.get(i).cloned(),
            None => {
                return Err(Diag::error(
                    "E-TYPE-MISMATCH",
                    span,
                    format!("the event {} has no argument `{name}`", crate::display::call(self.prog, e)),
                )
                .into());
            }
        })
    }
}

pub(super) fn step_prop(s: &Step, name: &str, span: Span) -> Halted<Option<Value>> {
    Ok(match name {
        "event" => Some(s.event.clone()),
        "reply" => Some(s.reply.clone()),
        "before" => Some(s.before.clone()),
        "after" => Some(s.after.clone()),
        "at" => return Err(Diag::unsupported(span, "`at` of a step: the engine has no clock").into()),
        _ => None,
    })
}

pub(super) fn trace_prop(t: &Trace, name: &str) -> Option<Value> {
    match name {
        "steps" => Some(Value::list(t.steps.clone())),
        "states" => Some(Value::list(t.states.clone())),
        _ => None,
    }
}
