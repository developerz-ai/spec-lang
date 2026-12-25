//! What the evaluator says of a law, of a trace that was made by hand: a start, and calls one after the other.

use crate::audit::Past;
use crate::draw::{Ended, Ran, STEPS};
use spec_lang_ir::{ERR_TAG, LawId, OK_TAG, RuleId};
use spec_lang_lir::eval::value::{Event, Step, Trace, Value, World};
use spec_lang_lir::eval::{Env, Halt, Machine, Trail};
use std::collections::BTreeSet;
use std::rc::Rc;

/// What the evaluator says of a law.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Verdict {
    True,
    False,
    /// It fails, so it does not hold.
    Fails,
    /// It is stopped, or says nothing.
    None,
}

/// A step: a call that ended. Nothing copies one: the traces of a small world share all they have in common.
#[derive(Debug)]
pub(super) struct Made<'l> {
    pub rule: RuleId,
    pub args: Vec<Value<'l>>,
    pub reply: Value<'l>,
    pub after: Vec<Value<'l>>,
}

impl<'l> Made<'l> {
    /// The step a run made; `None` when it was stopped.
    pub fn of(at: &Machine<'l>, rule: RuleId, before: &[Value<'l>], args: &[Value<'l>], ran: &Ran<'l>) -> Option<Self> {
        let (tag, v, after) = match &ran.ended {
            Ended::Gives(v) => (OK_TAG, v.clone(), ran.world.clone()),
            Ended::Fails(f) => (ERR_TAG, Value::Failure(f.clone()), before.to_vec()),
            Ended::Stops(_) | Ended::Undecided => return None,
        };
        let reply = Value::Variant(at.lir.result_type, tag, Rc::new(vec![v]));
        Some(Made { rule, args: args.to_vec(), reply, after })
    }
}

/// What the evaluator says of a law, of these steps from this world and these values of its other parameters. With the
/// steps of the evaluation; the places that it got past go into `past`.
pub(super) fn verdict<'l>(
    at: &Machine<'l>,
    l: LawId,
    start: &[Value<'l>],
    steps: &[&Made<'l>],
    others: &[Value<'l>],
    past: Option<&mut BTreeSet<Past>>,
) -> (Verdict, u64) {
    let law = at.lir.law(l);
    let mut m = at.fork_within(STEPS);
    m.trail = past.is_some().then(Trail::default);
    let mut env = Env::default();
    let mut others = others.iter();
    for (i, p) in law.params.iter().enumerate() {
        let v = if Some(i) == law.trace { Some(trace(at, start, steps)) } else { others.next().cloned() };
        v.into_iter().for_each(|v| env.push(&p.name, v));
    }
    let given = match m.eval(&mut env, &law.body) {
        Ok(Value::Bool(true)) => Verdict::True,
        Ok(Value::Bool(false)) => Verdict::False,
        Err(Halt::Fail(_)) => Verdict::Fails,
        Ok(_) | Err(_) => Verdict::None,
    };
    if let (Some(past), Some(new)) = (past, m.trail.take()) {
        past.extend(new.past);
    }
    (given, STEPS - m.steps_left())
}

fn trace<'l>(at: &Machine<'l>, start: &[Value<'l>], steps: &[&Made<'l>]) -> Value<'l> {
    let mut m = at.fork();
    // With the time of its clock, at which the call behind it is made.
    let mut world = |states: &[Value<'l>], index| {
        m.world = states.to_vec();
        match m.world_value() {
            Value::World(w) => (Value::World(Rc::new(World { index, ..(*w).clone() })), w.at),
            other => (other, 0),
        }
    };
    let (first, mut at) = world(start, 0);
    let mut trace = Trace { states: vec![first], ..Trace::default() };
    for (index, made) in steps.iter().enumerate() {
        let (before, (after, later)) = (trace.states[index].clone(), world(&made.after, index + 1));
        let event = Value::Event(Rc::new(Event { rule: made.rule, args: made.args.clone() }));
        let step = Step { event, reply: made.reply.clone(), before, after: after.clone(), at, index };
        trace.steps.push(Value::Step(Rc::new(step)));
        trace.states.push(after);
        at = later;
    }
    Value::Trace(Rc::new(trace))
}
