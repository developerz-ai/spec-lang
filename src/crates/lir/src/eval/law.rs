//! Laws over random traces, drawn as the engine draws them: trace `i` of a
//! law uses seed `seed_for(seed, law, i)`; odd traces start from a random
//! lawful world, even ones from the initial world after up to `prefix`
//! random calls of the law's start rules; then `steps` random calls of the
//! traced rules; then the other parameters. The law must hold of every prefix.
//! A false law is reported, not shrunk (the engine's shrinking changes the message, never the verdict).

use super::generate::{Draw, value};
use super::machine::{Env, Machine};
use super::reach::Around;
use super::run::{Ctx, Ended, halt_diag, passed, stopped, world};
use super::show::show;
use super::value::{Event, Step, Trace, Value};
use crate::program::{Law, Lir};
use spec_lang_diag::{Diag, Severity};
use spec_lang_ir::{LawId, Mentions, RuleId};
use spec_lang_world::draw::SETS;
use spec_lang_world::parallel::{RunResult, decide};
use spec_lang_world::{Record, Rng, Weight, seed_for};
use std::rc::Rc;

/// Tries to draw one lawful start world.
const WORLD_TRIES: u32 = 200;

/// One executed trace.
struct TraceRun<'l> {
    /// It started from a drawn lawful world, not from the initial one.
    lawful_start: bool,
    steps: Vec<(Rc<Event<'l>>, Value<'l>)>,
    /// The start world, then the world after each step.
    worlds: Vec<Vec<Value<'l>>>,
    /// Why the call after the last step has no reply. The steps before it are a trace all the same.
    stopped: Option<Diag>,
}

impl<'l> TraceRun<'l> {
    /// A trace without steps, from a drawn world.
    fn at(world: Vec<Value<'l>>) -> Self {
        TraceRun { lawful_start: true, steps: Vec::new(), worlds: vec![world], stopped: None }
    }

    /// The run as a law sees it.
    fn trace(&self) -> Trace<'l> {
        let states: Vec<Value<'l>> = self.worlds.iter().map(|w| Value::World(Rc::new(w.clone()))).collect();
        let steps = self.steps.iter().zip(states.iter().zip(states.iter().skip(1)));
        let steps = steps.map(|((event, reply), (before, after))| {
            Value::Step(Rc::new(Step {
                event: Value::Event(event.clone()),
                reply: reply.clone(),
                before: before.clone(),
                after: after.clone(),
            }))
        });
        Trace { steps: steps.collect(), states }
    }
}

/// Why a law does not hold of a trace.
enum How {
    False,
    /// It gives no Bool: a failure, an error, a hole.
    Stopped(Diag),
}

impl How {
    fn weight(&self) -> Weight {
        match self {
            How::False => Weight::Failed,
            How::Stopped(d) => Weight::of(d.code),
        }
    }
}

/// Why the law does not hold of a trace, the other parameters fixed.
fn ask<'l>(ctx: &Ctx<'l>, law: &'l Law, trace: Trace<'l>, others: &[Value<'l>]) -> Option<How> {
    let mut m = match ctx.machine() {
        Ok(m) => m,
        Err(d) => return Some(How::Stopped(d)),
    };
    let mut env = Env::default();
    let trace = Value::Trace(Rc::new(trace));
    let mut others = others.iter();
    for (i, p) in law.params.iter().enumerate() {
        if Some(i) == law.trace {
            env.push(&p.name, trace.clone());
        } else if let Some(v) = others.next() {
            env.push(&p.name, v.clone());
        }
    }
    match m.eval(&mut env, &law.body) {
        Ok(Value::Bool(true)) => None,
        Ok(Value::Bool(false)) => Some(How::False),
        Ok(_) => Some(How::Stopped(Diag::error("E-TYPE-MISMATCH", law.body.span, "a law is a Bool"))),
        Err(super::machine::Halt::Fail(f)) => Some(How::Stopped(
            Diag::new(Severity::Failure, "F-LAW", format!("the law failed with {} instead of giving a Bool", f.name))
                .with_span(law.body.span),
        )),
        Err(h) => Some(How::Stopped(halt_diag(h, ctx.lir))),
    }
}

/// The law on every prefix of the trace, the empty one included. Of those that break it the heaviest, then the shortest,
/// with the number of its steps.
fn judge<'l>(ctx: &Ctx<'l>, law: &'l Law, trace: &Trace<'l>, others: &[Value<'l>]) -> Option<(usize, How)> {
    let prefix = |n: usize| Trace { steps: trace.steps[..n].to_vec(), states: trace.states[..=n].to_vec() };
    if law.whole_decides && ask(ctx, law, prefix(trace.steps.len()), others).is_none() {
        return None;
    }
    let mut found: Option<(usize, How)> = None;
    for at in 0..=trace.steps.len() {
        let Some(how) = ask(ctx, law, prefix(at), others) else { continue };
        let weight = how.weight();
        if found.as_ref().is_none_or(|(_, heaviest)| heaviest.weight() < weight) {
            found = Some((at, how));
        }
        if weight == Weight::Failed {
            break;
        }
    }
    found
}

pub(crate) fn run_law(ctx: &Ctx<'_>, l: LawId) -> Ended {
    let lir = ctx.lir;
    let cfg = ctx.cfg;
    let law = lir.law(l);
    let assumed = law.starts_under.contains(&l);
    let one = |ctx: &mut Ctx<'_>, i| {
        let (run, sets) = match one_trace(ctx, l, i) {
            Ok(t) => t,
            Err(d) => return RunResult { tally: 0, failure: Some(d), record: None },
        };
        let record = cfg.digests.then(|| recorded(lir, law, &run, &sets));
        let trace = run.trace();
        let mut worst: Option<(usize, How)> = None;
        for others in &sets {
            match judge(ctx, law, &trace, others) {
                // The start was drawn before the sets. Where one refutes it, it was never allowed: nothing counts.
                Some((0, How::False)) if run.lawful_start && assumed => {
                    return RunResult { tally: 0, failure: None, record };
                }
                Some(found) if worst.as_ref().is_none_or(|(_, how)| how.weight() < found.1.weight()) => {
                    worst = Some(found);
                }
                _ => {}
            }
        }
        let failure = match worst {
            Some((n, How::False)) => Some(
                Diag::new(
                    Severity::Failure,
                    "F-LAW",
                    format!("law {} is false after {n} step(s) of trace {i}", law.info.name),
                )
                .with_span(law.body.span)
                .with_note(format!(
                    "trace {i}, seed {}; `spec-lang test` shrinks it",
                    seed_for(cfg.seed, &law.info.qualified, u64::from(i))
                )),
            ),
            Some((_, How::Stopped(d))) => Some(d),
            // Of a trace that stopped nothing more is known.
            None => run.stopped,
        };
        RunResult { tally: 0, failure, record }
    };
    let merged = decide(cfg.traces, cfg.jobs, |d: &Diag| Weight::of(d.code), || Ctx::new(lir, cfg), one);
    match merged.first {
        None => passed(merged.digest),
        Some((_, d)) => stopped(d),
    }
}

/// What a trace saw: each call and what it gave, the world after the last, each set of the law's other parameters.
fn recorded(lir: &Lir, law: &Law, run: &TraceRun<'_>, sets: &[Vec<Value<'_>>]) -> Record {
    let mut record = Record::default();
    for (event, reply) in &run.steps {
        record.line(&format!("{} -> {}", show(lir, &Value::Event(event.clone())), show(lir, reply)));
    }
    if let Some(end) = run.worlds.last() {
        world(lir, end, &mut record);
    }
    for set in sets {
        let params = law.params.iter().enumerate().filter(|(i, _)| Some(*i) != law.trace).map(|(_, p)| p);
        params.zip(set).for_each(|(p, v)| record.value(&p.name, &show(lir, v)));
    }
    record
}

fn one_trace<'l>(ctx: &Ctx<'l>, l: LawId, i: u32) -> Result<(TraceRun<'l>, Vec<Vec<Value<'l>>>), Diag> {
    let law = ctx.lir.law(l);
    let seed = seed_for(ctx.cfg.seed, &law.info.qualified, u64::from(i));
    let mut rng = Rng::new(seed);
    let drawn = if i % 2 == 1 { lawful_world(ctx, l, &mut rng)? } else { None };
    let (start, broke_with) = drawn.unzip();
    let run = generate(ctx, &mut rng, law, start)?;
    let sets = match broke_with.flatten() {
        Some(others) => vec![others],
        None => {
            (0..sets(law)).map(|_| other_params(ctx, law, &run, &law.mentions, &mut rng)).collect::<Result<_, _>>()?
        }
    };
    Ok((run, sets))
}

/// A world, and the other parameters with which the law itself cannot be evaluated on it: the trace is judged with these.
type Drawn<'l> = (Vec<Value<'l>>, Option<Vec<Value<'l>>>);

/// A world drawn from the states' declared types on which none of the laws that narrow the starts of `l` is false;
/// `None` when no try gave one.
fn lawful_world<'l>(ctx: &Ctx<'l>, l: LawId, rng: &mut Rng) -> Result<Option<Drawn<'l>>, Diag> {
    let lir = ctx.lir;
    let mut m = ctx.machine()?;
    let initial = m.world.clone();
    'worlds: for attempt in 0..WORLD_TRIES {
        let rng = &mut Rng::new(rng.next_u64());
        let mut states = Vec::new();
        let mut draw = Draw::new(rng, Around::world(&initial), &lir.law(l).mentions);
        for (s, at_first) in lir.states.iter().zip(&initial) {
            let drawn = if attempt > 0 && draw.keeps() {
                at_first.clone()
            } else {
                value(&mut m, &mut draw, &s.check).map_err(|e| e.into_diag(s.info.span))?
            };
            states.push(drawn);
        }
        let alone = TraceRun::at(states.clone());
        let mut broke_with = None;
        for under in &lir.law(l).starts_under {
            let asked = lir.law(*under);
            for _ in 0..sets(asked) {
                let others = other_params(ctx, asked, &alone, &lir.law(l).mentions, rng)?;
                match ask(ctx, asked, alone.trace(), &others) {
                    None => {}
                    Some(How::False) => continue 'worlds,
                    // Only a clean `false` says no. The law itself is judged on this world; another is red by its own
                    // check.
                    Some(How::Stopped(_)) if *under == l && broke_with.is_none() => broke_with = Some(others),
                    Some(How::Stopped(_)) => {}
                }
            }
        }
        return Ok(Some((states, broke_with)));
    }
    Ok(None)
}

/// How many sets of its other parameters a law is asked with. Without any there is one way to ask.
fn sets(law: &Law) -> usize {
    if law.params.len() == 1 { 1 } else { SETS }
}

/// One set of the parameters besides the trace, drawn after it: one of its worlds is in reach of all of them, and the
/// call that led there. `mentions` are those of the law that is checked, also where `law` only narrows its starts.
fn other_params<'l>(
    ctx: &Ctx<'l>,
    law: &'l Law,
    run: &TraceRun<'l>,
    mentions: &'l Mentions,
    rng: &mut Rng,
) -> Result<Vec<Value<'l>>, Diag> {
    let mut out = Vec::new();
    if law.params.len() == 1 {
        return Ok(out);
    }
    let mut m = ctx.machine()?;
    let at = usize::try_from(rng.below(run.worlds.len() as u64)).unwrap_or(0);
    let call = at.checked_sub(1).and_then(|i| run.steps.get(i)).map(|(e, _)| &**e);
    let around = Around { call, world: run.worlds.get(at).map(Vec::as_slice) };
    let mut draw = Draw::new(rng, around, mentions);
    for (i, p) in law.params.iter().enumerate() {
        if Some(i) != law.trace {
            out.push(value(&mut m, &mut draw, &p.check).map_err(|e| e.into_diag(law.info.span))?);
        }
    }
    Ok(out)
}

fn random_event<'l>(
    ctx: &Ctx<'l>,
    m: &mut Machine<'l>,
    rng: &mut Rng,
    rules: &[RuleId],
    mentions: &'l Mentions,
) -> Result<Rc<Event<'l>>, Diag> {
    let Some(&rule) = rng.pick(rules) else {
        return Err(Diag::new(Severity::Error, "E-GEN", "a trace with no rules"));
    };
    let world = m.world.clone();
    let mut draw = Draw::new(rng, Around::world(&world), mentions);
    let mut args = Vec::new();
    for p in &ctx.lir.rule(rule).params {
        args.push(value(m, &mut draw, &p.check).map_err(|e| e.into_diag(ctx.lir.rule(rule).info.span))?);
    }
    Ok(Rc::new(Event { rule, args }))
}

/// Call a rule from outside; its reply as `Ok(v)` or `Err(failure)`.
fn call<'l>(ctx: &Ctx<'l>, m: &mut Machine<'l>, e: &Event<'l>) -> Result<Value<'l>, Diag> {
    let lir = ctx.lir;
    let (tag, v) = match m.step(e.rule, e.args.clone()) {
        Ok(Ok(v)) => (spec_lang_ir::OK_TAG, v),
        Ok(Err(f)) => (spec_lang_ir::ERR_TAG, Value::Failure(f)),
        Err(h) => {
            let call = show(lir, &Value::Event(Rc::new(e.clone())));
            return Err(halt_diag(h, lir).with_note(format!("while running {call}")));
        }
    };
    Ok(Value::Variant(lir.result_type, tag, Rc::new(vec![v])))
}

fn generate<'l>(
    ctx: &Ctx<'l>,
    rng: &mut Rng,
    law: &'l Law,
    start: Option<Vec<Value<'l>>>,
) -> Result<TraceRun<'l>, Diag> {
    let mut m = ctx.machine()?;
    let lawful_start = start.is_some();
    let n_prefix = match start {
        Some(w) => {
            m.world = w;
            0
        }
        None => rng.below(u64::from(ctx.cfg.prefix) + 1),
    };
    // Where every rule of the modules reaches a foreign body, the initial world is the one that is known to be reached.
    let n_prefix = if law.start_rules.is_empty() { 0 } else { n_prefix };
    for _ in 0..n_prefix {
        let e = random_event(ctx, &mut m, rng, &law.start_rules, &law.mentions)?;
        call(ctx, &mut m, &e)?;
    }
    let mut run = TraceRun { lawful_start, steps: Vec::new(), worlds: vec![m.world.clone()], stopped: None };
    for _ in 0..ctx.cfg.steps {
        let e = random_event(ctx, &mut m, rng, &law.traced, &law.mentions)?;
        match call(ctx, &mut m, &e) {
            Ok(r) => run.steps.push((e, r)),
            Err(d) => {
                run.stopped = Some(d);
                break;
            }
        }
        run.worlds.push(m.world.clone());
    }
    Ok(run)
}
