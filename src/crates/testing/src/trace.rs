//! Random traces: a start world reached by random calls, then random calls
//! of the traced rules, every argument generated from its parameter's type.

use crate::generate::{Draw, Pools, value};
use crate::scenario::{Ctx, halt_diag};
use spec_lang_diag::{Diag, Severity};
use spec_lang_engine::{Event, Interp, Outcome, Snapshot, Step, Tail, Trace, Value, World};
use spec_lang_ir::visit::reaches_foreign;
use spec_lang_ir::*;
use spec_lang_world::Rng;
use std::rc::Rc;

/// One executed trace.
#[derive(Clone, Debug, Default)]
pub(crate) struct TraceRun {
    /// A start world drawn from the types and laws, when the trace did not
    /// start from the initial world.
    pub(crate) start: Option<World>,
    /// Calls that built the start world (not part of `t`).
    pub(crate) prefix: Vec<(Rc<Event>, Value)>,
    /// The trace's steps with their replies.
    pub(crate) steps: Vec<(Rc<Event>, Value)>,
    /// The start world, then the world after each step.
    pub(crate) worlds: Vec<World>,
    /// Why the call after the last step has no reply. The steps before it are a trace all the same.
    pub(crate) stopped: Option<Diag>,
}

impl TraceRun {
    /// A trace without steps, from `w`.
    pub(crate) fn at(w: World) -> Self {
        TraceRun { start: Some(w.clone()), worlds: vec![w], ..TraceRun::default() }
    }

    /// The run as a law sees it.
    pub(crate) fn trace(&self) -> Trace {
        let world = |(i, w): (u32, &World)| Value::World(Rc::new(Snapshot { world: w.clone(), index: i }));
        let states: Vec<Value> = (0..).zip(&self.worlds).map(world).collect();
        let around = states.iter().zip(states.iter().skip(1)).zip(self.worlds.iter().skip(1));
        let steps = (0..).zip(&self.steps).zip(around);
        let steps = steps.map(|((index, (event, reply)), ((before, after), end))| {
            Value::Step(Rc::new(Step {
                event: Value::Event(event.clone()),
                reply: reply.clone(),
                at: end.now,
                index,
                before: before.clone(),
                after: after.clone(),
            }))
        });
        Trace { steps: steps.collect(), states, tail: Tail::default() }
    }

    /// The run up to its first `n` steps. It did not stop there.
    pub(crate) fn cut(mut self, n: usize) -> Self {
        if n < self.steps.len() {
            self.stopped = None;
            self.steps.truncate(n);
            self.worlds.truncate(n + 1);
        }
        self
    }
}

/// A step's reply: `Ok(v)`, or `Err(e)` holding the failure (card, Traces).
fn reply(prog: &Program, o: Outcome) -> Value {
    let (tag, v) = match o {
        Outcome::Ok(v) => (OK_TAG, v),
        Outcome::Refused(f) => (ERR_TAG, Value::Failure(f)),
    };
    Value::Variant(prog.result_type, tag, Rc::new(vec![v]))
}

fn call(ctx: &Ctx<'_>, it: &mut Interp<'_>, e: &Event) -> Result<Value, Diag> {
    let call = spec_lang_engine::display::call(ctx.prog, e);
    let Some(rule) = e.rule() else {
        return Err(Diag::new(Severity::Error, "E-UNSUPPORTED", format!("unsupported: {call}")));
    };
    let span = ctx.prog.rule(rule).info.name_span;
    it.step(rule, e.args.clone())
        .map(|o| reply(ctx.prog, o))
        .map_err(|h| halt_diag(ctx.prog, h, Some(span)).with_note(format!("while running {call}")))
}

/// The rules whose calls may build a start world: every rule of the modules
/// that own the traced rules, except one that can reach a `foreign` body
/// (only a backend runs it; a traced rule that reaches one still blocks).
pub(crate) fn prefix_rules(prog: &Program, traced: &[RuleId]) -> Vec<RuleId> {
    beside(prog, traced).filter(|r| !reaches_foreign(prog, *r)).collect()
}

/// Every rule of the modules that own the traced rules.
pub(crate) fn beside(prog: &Program, traced: &[RuleId]) -> impl Iterator<Item = RuleId> {
    let modules: Vec<ModuleId> = traced.iter().map(|r| prog.rule(*r).info.module).collect();
    let rules = (0..prog.rules.len()).map(|i| RuleId(u32::try_from(i).unwrap_or(0)));
    rules.filter(move |r| modules.contains(&prog.rule(*r).info.module))
}

fn random_event(ctx: &Ctx<'_>, it: &mut Interp<'_>, rng: &mut Rng, rules: &[RuleId]) -> Result<Rc<Event>, Diag> {
    let Some(&rule) = rng.pick(rules) else {
        return Err(Diag::new(Severity::Error, "E-GEN", "a trace with no rules"));
    };
    let pools = Pools::from_worlds(ctx.prog, std::iter::once(&it.world));
    let mut args = Vec::new();
    for p in &ctx.prog.rule(rule).params {
        args.push(value(it, &mut Draw::new(rng, &pools, &ctx.shapes), &p.ty).map_err(|e| e.into_diag(p.span))?);
    }
    Ok(Rc::new(Event::call(rule, args)))
}

/// Generate and run one trace: from `start` if given, else from the initial
/// world and up to `prefix` random calls. It is an error when it has no start.
pub(crate) fn generate(
    ctx: &Ctx<'_>,
    rng: &mut Rng,
    traced: &[RuleId],
    prefix: &[RuleId],
    start: Option<World>,
) -> Result<TraceRun, Diag> {
    let mut it = ctx.interp()?;
    let mut run = TraceRun { start: start.clone(), ..TraceRun::default() };
    let n_prefix = match start {
        Some(w) => {
            it.world = w;
            0
        }
        None => rng.below(u64::from(ctx.cfg.prefix) + 1),
    };
    // Where every rule of the modules reaches a foreign body, the initial world is the one that is known to be reached.
    let n_prefix = if prefix.is_empty() { 0 } else { n_prefix };
    for _ in 0..n_prefix {
        let e = random_event(ctx, &mut it, rng, prefix)?;
        let r = call(ctx, &mut it, &e)?;
        run.prefix.push((e, r));
    }
    run.worlds.push(it.world.clone());
    for _ in 0..ctx.cfg.steps {
        let e = random_event(ctx, &mut it, rng, traced)?;
        match call(ctx, &mut it, &e) {
            Ok(r) => run.steps.push((e, r)),
            Err(d) => {
                run.stopped = Some(d);
                break;
            }
        }
        run.worlds.push(it.world.clone());
    }
    Ok(run)
}

/// Run fixed calls again from the same start: used while shrinking.
pub(crate) fn replay(
    ctx: &Ctx<'_>,
    start: &Option<World>,
    prefix: &[Rc<Event>],
    steps: &[Rc<Event>],
) -> Result<TraceRun, Diag> {
    let mut it = ctx.interp()?;
    if let Some(w) = start {
        it.world = w.clone();
    }
    let mut run = TraceRun { start: start.clone(), ..TraceRun::default() };
    for e in prefix {
        let r = call(ctx, &mut it, e)?;
        run.prefix.push((e.clone(), r));
    }
    run.worlds.push(it.world.clone());
    for e in steps {
        let r = call(ctx, &mut it, e)?;
        run.steps.push((e.clone(), r));
        run.worlds.push(it.world.clone());
    }
    Ok(run)
}
