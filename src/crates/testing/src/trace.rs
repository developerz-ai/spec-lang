//! Random traces: a start world reached by random calls, then random calls
//! of the traced rules, every argument generated from its parameter's type.
//! What those calls cause happens too, in any order the language allows and between them: a run is a list of choices.

use crate::generate::{Draw, Pools, value};
use crate::scenario::{Ctx, halt_diag};
use spec_lang_diag::{Diag, Severity};
use spec_lang_engine::{Event, Halted, Interp, Snapshot, Step, Tail, Trace, Value, World};
use spec_lang_ir::visit::reaches_foreign;
use spec_lang_ir::*;
use spec_lang_world::Rng;
use spec_lang_world::choice::{self, Kind, View};
use std::collections::BTreeSet;
use std::rc::Rc;

/// One thing that happens next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Choice {
    Call(Rc<Event>),
    /// The n-th thing that waits runs: a listener.
    Ready(u32),
    /// The n-th delivery that was made comes once more.
    Again(u32),
}

impl Choice {
    /// The call it is, if it is one.
    pub fn call(&self) -> Option<&Rc<Event>> {
        match self {
            Choice::Call(e) => Some(e),
            Choice::Ready(_) | Choice::Again(_) => None,
        }
    }
}

/// How much may follow the calls that lead to a start.
const SETTLED: u32 = 100;

/// Choices one after the other, each with the steps it made: a call makes one.
#[derive(Clone, Debug, Default)]
pub(crate) struct Part {
    choices: Vec<Choice>,
    /// How many steps there were when each choice was done.
    made: Vec<usize>,
}

impl Part {
    fn did(&mut self, choice: Choice, steps: usize) {
        self.choices.push(choice);
        self.made.push(steps);
    }

    pub(crate) fn choices(&self) -> &[Choice] {
        &self.choices
    }

    /// Each choice with the numbers of the steps it made.
    pub(crate) fn turns(&self) -> impl Iterator<Item = (&Choice, std::ops::Range<usize>)> {
        let from = std::iter::once(0).chain(self.made.iter().copied());
        self.choices.iter().zip(from.zip(self.made.iter().copied())).map(|(c, (from, to))| (c, from..to))
    }

    /// The choices that led to the first `n` steps.
    fn cut(&mut self, n: usize) {
        let last = self.made.iter().position(|made| *made >= n).map_or(self.made.len(), |i| i + 1);
        let last = if n == 0 { 0 } else { last };
        self.choices.truncate(last);
        self.made.truncate(last);
        self.made.iter_mut().for_each(|made| *made = (*made).min(n));
    }
}

/// One executed trace.
#[derive(Clone, Debug, Default)]
pub(crate) struct TraceRun {
    /// A start world drawn from the types and laws, when the trace did not
    /// start from the initial world.
    pub(crate) start: Option<World>,
    /// The steps that built the start world (not part of `t`).
    pub(crate) prefix: Vec<(Rc<Event>, Value)>,
    /// The choices that made them.
    pub(crate) before: Part,
    /// The choices that made the trace.
    pub(crate) after: Part,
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
            self.after.cut(n);
        }
        self
    }

    /// Does what `choice` says in `it`, and keeps the steps it made. `false`: it is not possible there.
    fn step(&mut self, ctx: &Ctx<'_>, it: &mut Interp<'_>, choice: Choice) -> Result<bool, Diag> {
        let done = perform(ctx, it, &choice);
        for r in it.machine.log.take().into_iter().flatten() {
            self.steps.push((Rc::new(r.event), r.reply));
            self.worlds.push(r.after);
        }
        it.machine.log = Some(Vec::new());
        let done = done?;
        if done {
            self.after.did(choice, self.steps.len());
        }
        Ok(done)
    }

    /// Runs what waits, `pick` saying which of several first: nothing is under way where a trace starts. Events that
    /// cause each other for ever are, after [`SETTLED`] of them.
    fn settle(&mut self, ctx: &Ctx<'_>, it: &mut Interp<'_>, mut pick: impl FnMut(u32) -> u32) -> Result<(), Diag> {
        for _ in 0..SETTLED {
            match count(it.waiting()) {
                0 => break,
                n => self.step(ctx, it, Choice::Ready(pick(n)))?,
            };
        }
        Ok(())
    }

    /// Take what happened so far as what led to the start, which is where `it` is. A delivery made before it does not
    /// come again after it: no step of the trace caused that one.
    fn starts(&mut self, it: &mut Interp<'_>) {
        if !it.world.flight.again.is_empty() {
            Rc::make_mut(&mut it.world.flight).again.clear();
        }
        self.prefix = std::mem::take(&mut self.steps);
        self.before = std::mem::take(&mut self.after);
        self.worlds = vec![it.world.clone()];
    }
}

fn perform(ctx: &Ctx<'_>, it: &mut Interp<'_>, choice: &Choice) -> Result<bool, Diag> {
    let ran = |r: Halted<bool>| r.map_err(|h| halt_diag(ctx.prog, h, None));
    match choice {
        Choice::Call(e) => {
            let call = spec_lang_engine::display::call(ctx.prog, e);
            let Some(rule) = e.rule() else {
                return Err(Diag::new(Severity::Error, "E-UNSUPPORTED", format!("unsupported: {call}")));
            };
            let span = ctx.prog.rule(rule).info.name_span;
            let done = it.step(rule, e.args.clone()).map(|_| true);
            done.map_err(|h| halt_diag(ctx.prog, h, Some(span)).with_note(format!("while running {call}")))
        }
        Choice::Ready(n) => ran(it.run_ready(*n as usize)),
        Choice::Again(n) => ran(it.run_again(*n as usize)),
    }
}

/// An interpreter that keeps what happens, step by step, and lets a delivery come twice.
fn traced<'p>(ctx: &Ctx<'p>, start: &Option<World>) -> Result<Interp<'p>, Diag> {
    let mut it = ctx.interp()?;
    if let Some(w) = start {
        it.world = w.clone();
    }
    it.machine.log = Some(Vec::new());
    it.machine.policy.again = true;
    Ok(it)
}

/// The rules whose calls may build a start world: every rule of the modules
/// that own the traced rules and those they cause, except one that can reach a
/// `foreign` body (only a backend runs it; a traced rule that reaches one still
/// blocks), and one that an event of the program calls.
pub(crate) fn prefix_rules(prog: &Program, set: &TraceSet) -> Vec<RuleId> {
    let (caused, heard) = (prog.caused_by(set), heard(prog, &prog.emitted()));
    beside(prog, &caused).filter(|r| !heard.contains(r) && !reaches_foreign(prog, *r)).collect()
}

/// The traced rules that a trace calls: not one that listens to an event which the trace emits. That one runs when the
/// event does, with what it carries.
pub(crate) fn called(prog: &Program, set: &TraceSet) -> Vec<RuleId> {
    let emitted = prog.caused_by(set).into_iter().flat_map(|r| prog.emitted_by(r)).collect();
    let heard = heard(prog, &emitted);
    set.rules.iter().copied().filter(|r| !heard.contains(r)).collect()
}

/// Who listens to one of `events`.
fn heard(prog: &Program, events: &BTreeSet<EventId>) -> BTreeSet<RuleId> {
    events.iter().flat_map(|e| prog.event(*e).listeners.iter().map(|l| l.rule)).collect()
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

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// What happens next in `it`, when `rules` may be called.
fn next(ctx: &Ctx<'_>, it: &mut Interp<'_>, rng: &mut Rng, rules: &[RuleId]) -> Result<Option<Choice>, Diag> {
    let view = View { calls: !rules.is_empty(), ready: count(it.waiting()), again: count(it.repeatable()) };
    Ok(match choice::draw(rng, &view) {
        None => None,
        Some(Kind::Call) => Some(Choice::Call(random_event(ctx, it, rng, rules)?)),
        Some(Kind::Ready(n)) => Some(Choice::Ready(n)),
        Some(Kind::Again(n)) => Some(Choice::Again(n)),
    })
}

/// Generate and run one trace of the rules `calls` and what they cause: from `start` if given, else from the initial
/// world and up to `prefix` random calls. It is an error when it has no start.
pub(crate) fn generate(
    ctx: &Ctx<'_>,
    rng: &mut Rng,
    calls: &[RuleId],
    prefix: &[RuleId],
    start: Option<World>,
) -> Result<TraceRun, Diag> {
    let mut it = traced(ctx, &start)?;
    let mut run = TraceRun { start, ..TraceRun::default() };
    let n_prefix = if run.start.is_some() { 0 } else { rng.below(u64::from(ctx.cfg.prefix) + 1) };
    // Where every rule of the modules reaches a foreign body, the initial world is the one that is known to be reached.
    let n_prefix = if prefix.is_empty() { 0 } else { n_prefix };
    for _ in 0..n_prefix {
        let e = random_event(ctx, &mut it, rng, prefix)?;
        run.step(ctx, &mut it, Choice::Call(e))?;
        run.settle(ctx, &mut it, |n| choice::one_of(rng, n))?;
    }
    run.starts(&mut it);
    for _ in 0..ctx.cfg.steps {
        let Some(choice) = next(ctx, &mut it, rng, calls)? else { break };
        if let Err(d) = run.step(ctx, &mut it, choice) {
            run.stopped = Some(d);
            break;
        }
    }
    Ok(run)
}

/// Make fixed choices again from the same start: used while shrinking. One that is not possible any more is left out.
pub(crate) fn replay(
    ctx: &Ctx<'_>,
    start: &Option<World>,
    prefix: &[Choice],
    choices: &[Choice],
) -> Result<TraceRun, Diag> {
    let mut it = traced(ctx, start)?;
    let mut run = TraceRun { start: start.clone(), ..TraceRun::default() };
    for c in prefix {
        run.step(ctx, &mut it, c.clone())?;
    }
    run.settle(ctx, &mut it, |_| 0)?;
    run.starts(&mut it);
    for c in choices {
        run.step(ctx, &mut it, c.clone())?;
    }
    Ok(run)
}
