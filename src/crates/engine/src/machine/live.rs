//! `eventually` and `within`: what a trace must still reach (`docs/idea/28-standard-library.md`).

use crate::error::{Halt, Halted};
use crate::eval::{Env, runtime};
use crate::interp::Interp;
use crate::value::{Trace, Value};
use crate::world::World;
use spec_lang_diag::Diag;
use spec_lang_ir::{Expr, Name};
use spec_lang_syntax::Span;
use std::rc::Rc;

impl Interp<'_> {
    /// Whether `pred` is true of a world from `here` on: the one there, those of the steps behind it, then those of the
    /// tail, no later than `within` after it. What neither shows nor rules out is [`Halt::Unknown`].
    pub(crate) fn liveness(
        &mut self,
        env: &mut Env,
        trace: Name,
        here: Option<Name>,
        within: Option<&Expr>,
        pred: &Expr,
        span: Span,
    ) -> Halted<Value> {
        let Some(Value::Trace(trace)) = env.get(trace).cloned() else {
            return Err(runtime(span, "`eventually` and `within` are of a trace"));
        };
        let here = match here.map(|name| env.get(name)) {
            None => 0,
            Some(Some(Value::Step(step))) => step.index as usize + 1,
            Some(Some(Value::World(world))) => world.index as usize,
            Some(_) => return Err(runtime(span, "`eventually` and `within` start from a step or a state")),
        };
        let mut worlds = worlds(&trace).skip(here).peekable();
        let Some(from) = worlds.peek().map(|w| w.now) else {
            return Err(runtime(span, "a step that the trace does not have"));
        };
        let until = match within.map(|d| self.eval(env, d)).transpose()? {
            None => None,
            Some(Value::Time(d)) if d >= 0 => Some(from.saturating_add(d)),
            Some(_) => return Err(Diag::error("E-CLAIM", span, "`within` less than nothing").into()),
        };
        let pred = self.eval(env, pred)?;
        let snapshots = trace.states.iter().cloned().chain(tail(&trace)).skip(here);
        for (world, at) in snapshots.zip(worlds.map(|w| w.now)) {
            if until.is_some_and(|until| at > until) {
                return Ok(Value::Bool(false));
            }
            match self.apply(&pred, vec![world], span)? {
                Value::Bool(false) => {}
                holds => return Ok(holds),
            }
        }
        // All that happens before the end of the tail was seen, and at rest nothing happens any more.
        if trace.tail.rest || until.is_some_and(|until| until < trace.tail.end) {
            return Ok(Value::Bool(false));
        }
        Err(Halt::Unknown)
    }
}

fn worlds(trace: &Trace) -> impl Iterator<Item = &World> {
    let of_steps = trace.states.iter().filter_map(|v| if let Value::World(w) = v { Some(&w.world) } else { None });
    of_steps.chain(trace.tail.worlds.iter().map(|w| &w.world))
}

fn tail(trace: &Trace) -> impl Iterator<Item = Value> {
    trace.tail.worlds.iter().map(|w| Value::World(Rc::new(w.clone())))
}
