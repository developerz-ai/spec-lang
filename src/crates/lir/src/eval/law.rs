//! Laws over random traces, drawn as the engine draws them: trace `i` of a
//! law uses seed `seed_for(seed, law, i)`; odd traces start from a random
//! lawful world, even ones from the initial world after up to `prefix`
//! random calls of the law's start rules, all of them from the world of its
//! `@given` when it has one; then `steps` random calls of the
//! traced rules; then the other parameters. The law must hold of every prefix.
//! A law over two traces is asked of such a run and one beside it (`pair.rs`), as far as they had come after each turn.
//! A law without a trace is asked of drawn values, as a property is.
//! A false law is reported, not shrunk (the engine's shrinking changes the message, never the verdict).

use super::asked::{Asked, text};
use super::faults::{Point, follow, points};
use super::generate::{Draw, value};
use super::machine::Env;
use super::pair::Pair;
use super::reach::Around;
use super::run::{Ctx, Ended, args_of, halt_diag, passed, stopped, world};
use super::show::exact;
use super::trace::{Start, TraceRun, generate};
use super::value::{Step, Trace, Value, World};
use crate::program::{CheckWhat, Law, Lir, StateRole};
use crate::ty::LTy;
use spec_lang_diag::{Diag, Severity};
use spec_lang_ir::{ERR_TAG, LabelSet, LawId, Mentions};
use spec_lang_world::draw::SETS;
use spec_lang_world::kept::watched_enough;
use spec_lang_world::parallel::{RunResult, Tally, decide};
use spec_lang_world::{Config, Record, Rng, Weight, seed_for};
use std::rc::Rc;

/// Tries to draw one lawful start world.
const WORLD_TRIES: u32 = 200;

/// How often there are as many traces again, as long as a rule was called in vain.
const ROUNDS: u32 = 4;

/// The run as a law sees it.
fn trace<'l>(run: &TraceRun<'l>) -> Trace<'l> {
    let worlds = run.worlds().enumerate();
    let states: Vec<Value<'l>> =
        worlds.map(|(index, (w, at))| Value::World(Rc::new(World { states: w.clone(), at, index }))).collect();
    let steps = run.steps.iter().enumerate().zip(states.iter().zip(states.iter().skip(1)));
    let steps = steps.map(|((index, step), (before, after))| {
        Value::Step(Rc::new(Step {
            event: Value::Event(step.event.clone()),
            reply: step.reply.clone(),
            before: before.clone(),
            after: after.clone(),
            at: step.at,
            index,
        }))
    });
    Trace { steps: steps.collect(), states, tail: run.tail.clone() }
}

/// What a law is judged on: a run, or two that begin in one world.
struct Runs<'l> {
    first: TraceRun<'l>,
    pair: Option<Pair<'l>>,
}

impl<'l> Runs<'l> {
    fn all(&self) -> impl Iterator<Item = &TraceRun<'l>> {
        std::iter::once(&self.first).chain(self.pair.iter().map(|p| &p.second))
    }
}

/// The places where a law is asked, one after the other: each prefix of its trace, or two as far as they had come after
/// each turn.
struct Places<'l> {
    traces: Vec<Trace<'l>>,
    /// How many steps each trace has at each place.
    ends: Vec<[usize; 2]>,
    /// How many places come before two traces part. What is asked there is no case of a premise: anything is like itself.
    parted: usize,
}

impl<'l> Places<'l> {
    fn of(runs: &Runs<'l>) -> Self {
        let traces = runs.all().map(trace).collect();
        match &runs.pair {
            Some(pair) => Places { traces, ends: pair.ends.clone(), parted: pair.parted },
            None => Places { traces, ends: (0..=runs.first.steps.len()).map(|n| [n, 0]).collect(), parted: 0 },
        }
    }

    /// The traces at a place, in the order the law names them.
    fn at(&self, at: usize) -> Vec<Trace<'l>> {
        let prefix = |(t, n): (&Trace<'l>, &usize)| {
            let (steps, states) = (t.steps[..*n].to_vec(), t.states[..=*n].to_vec());
            Trace { steps, states, tail: t.tail.clone() }
        };
        self.traces.iter().zip(&self.ends[at]).map(prefix).collect()
    }
}

/// Why a law does not hold of its traces.
enum How {
    False,
    /// It gives no Bool: a failure, an error, a hole.
    Stopped(Diag),
    /// What comes after the trace was watched for as long as anybody looks, and neither shows nor rules out what the law
    /// asks of it. It does not break the law, and does not say that it holds.
    Open,
}

impl How {
    fn weight(&self) -> Weight {
        match self {
            How::False => Weight::Failed,
            How::Stopped(d) => Weight::of(d.code),
            How::Open => Weight::of("F-BLOCKED"),
        }
    }
}

/// Why the law does not hold of its traces, the other parameters fixed; of these parameters alone where it has none.
fn ask<'l>(ctx: &Ctx<'l>, law: &'l Law, traces: Vec<Trace<'l>>, others: &[Value<'l>]) -> Option<How> {
    let mut m = match ctx.machine() {
        Ok(m) => m,
        Err(d) => return Some(How::Stopped(d)),
    };
    let mut env = Env::default();
    let (mut traces, mut others) = (traces.into_iter().map(|t| Value::Trace(Rc::new(t))), others.iter().cloned());
    for p in &law.params {
        let given = if matches!(p.ty, LTy::Trace(_)) { traces.next() } else { others.next() };
        given.into_iter().for_each(|v| env.push(&p.name, v));
    }
    match m.eval(&mut env, &law.body) {
        Ok(Value::Bool(true)) => None,
        Ok(Value::Bool(false)) => Some(How::False),
        Ok(_) => Some(How::Stopped(Diag::error("E-TYPE-MISMATCH", law.body.span, "a law is a Bool"))),
        Err(super::machine::Halt::Fail(f)) => Some(How::Stopped(
            Diag::new(Severity::Failure, "F-LAW", format!("the law failed with {} instead of giving a Bool", f.name))
                .with_span(law.body.span),
        )),
        Err(super::machine::Halt::Open) => Some(How::Open),
        Err(h) => Some(How::Stopped(halt_diag(h, ctx.lir))),
    }
}

/// The law at every place, the start included; one that asks what comes after its trace, of all of it. Of those that
/// break it the heaviest, then the first, with its number.
fn judge<'l>(ctx: &Ctx<'l>, law: &'l Law, places: &Places<'l>, others: &[Value<'l>]) -> Option<(usize, How)> {
    let ask = |at| {
        let apart = (at < places.parted).then(|| ctx.notes.read(None));
        let how = ask(ctx, law, places.at(at), others);
        apart.map(|own| ctx.notes.read(own));
        how
    };
    let last = places.ends.len() - 1;
    // What comes after a prefix was not watched, and such traces are drawn short and long.
    if law.ahead {
        return ask(last).map(|how| (last, how));
    }
    if law.whole_decides && ask(last).is_none() {
        return None;
    }
    let mut found: Option<(usize, How)> = None;
    for at in 0..=last {
        let Some(how) = ask(at) else { continue };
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

pub(crate) fn run_law(ctx: &mut Ctx<'_>, l: LawId) -> Ended {
    if ctx.lir.law(l).trace.is_none() { of_values(ctx, l) } else { of_traces(ctx, l) }
}

/// A law without a trace: each run asks it once, in the initial world.
fn of_values(ctx: &Ctx<'_>, l: LawId) -> Ended {
    let (lir, cfg, law) = (ctx.lir, ctx.cfg, ctx.lir.law(l));
    let one = |ctx: &mut Ctx<'_>, run| {
        let args = match args_of(ctx, &law.info, &law.params, &law.mentions, run) {
            Ok(args) => args,
            Err(d) => return RunResult { tally: Asked::default(), failure: Some(d), record: None },
        };
        let failure = ask(ctx, law, Vec::new(), &args).map(|how| match how {
            How::False => Diag::new(Severity::Failure, "F-LAW", format!("law {} is false in run {run}", law.info.name))
                .with_span(law.body.span)
                .with_note(format!(
                    "run {run}, seed {}; `spec-lang test` shrinks it",
                    seed_for(cfg.seed, &law.info.qualified, u64::from(run))
                )),
            How::Stopped(d) => d,
            How::Open => undecided(cfg, law, false),
        });
        let mut record = Record::default();
        with(lir, law, &args, &mut record);
        RunResult { tally: ctx.notes.take(), failure, record: cfg.digests.then_some(record) }
    };
    let start = || Ctx::new(lir, cfg, text(lir, &CheckWhat::Law(l)));
    let runs = if law.params.is_empty() { 1 } else { cfg.runs };
    let merged = decide(runs, cfg.jobs, |d: &Diag| Weight::of(d.code), start, one);
    match merged.first {
        None => passed(merged.digest, merged.tally),
        Some((_, d)) => stopped(d),
    }
}

/// The world of a law's `@given`, once for the check: it can be built, no law that narrows the starts is false of it, and
/// no run is under way there whose steps the law's traces cannot have.
pub(super) fn given(ctx: &mut Ctx<'_>, l: LawId) -> Result<(), Diag> {
    let lir = ctx.lir;
    let law = lir.law(l);
    if law.given.is_empty() {
        return Ok(());
    }
    ctx.stand_at(l)?;
    let m = ctx.at_the_given()?;
    let world = m.seen();
    if let Admitted::No(by) = admits(ctx, l, &world, &mut Rng::new(0))? {
        let what = format!("law `{}` is false of the world this `@given` makes", lir.law(by).info.name);
        return Err(Diag::error("E-WORLD", law.info.span, what));
    }
    if let Some(task) = m.under_way().find(|task| !law.caused.contains(task)) {
        let what =
            format!("`{}` waits in this world, and `{}` does not trace it", lir.rule(task).info.name, law.info.name);
        return Err(Diag::error("E-OPEN", law.info.span, what));
    }
    Ok(())
}

fn of_traces(ctx: &mut Ctx<'_>, l: LawId) -> Ended {
    if let Err(d) = given(ctx, l) {
        return stopped(d);
    }
    let lir = ctx.lir;
    let cfg = ctx.cfg;
    let law = lir.law(l);
    let assumed = law.starts_under.contains(&l);
    let points = points(ctx, law);
    let one = |ctx: &mut Ctx<'_>, i: u32| {
        // The law may be asked while a start is looked for. Only a trace that counts meets its premises.
        let own = ctx.notes.read(None);
        let planned = i.checked_sub(cfg.traces).and_then(|at| points.get(at as usize));
        let made = planned.map_or_else(|| one_trace(ctx, l, i), |point| planned_trace(ctx, l, *point, i));
        ctx.notes.read(own);
        let (runs, sets) = match made {
            Ok(t) => t,
            Err(d) => return RunResult { tally: Asked::default(), failure: Some(d), record: None },
        };
        let record = cfg.digests.then(|| recorded(lir, law, &runs, &sets));
        let places = Places::of(&runs);
        let (mut worst, mut open): (Option<(usize, How)>, bool) = (None, false);
        for others in &sets {
            match judge(ctx, law, &places, others) {
                // The start was drawn before the sets. Where one refutes it, it was never allowed: nothing counts.
                Some((0, How::False)) if runs.first.lawful_start && assumed => {
                    ctx.notes.take();
                    return RunResult { tally: Asked::default(), failure: None, record };
                }
                Some((_, How::Open)) => open = true,
                Some(found) if worst.as_ref().is_none_or(|(_, how)| how.weight() < found.1.weight()) => {
                    worst = Some(found);
                }
                _ => {}
            }
        }
        let failure = match worst {
            Some((n, How::False)) => Some(
                Diag::new(Severity::Failure, "F-LAW", {
                    let what = if law.beside.is_some() { "turn(s) of the pair" } else { "step(s) of trace" };
                    format!("law {} is false after {n} {what} {i}", law.info.name)
                })
                .with_span(law.body.span)
                .with_note(format!(
                    "trace {i}, seed {}; `spec-lang test` shrinks it",
                    seed_for(cfg.seed, &law.info.qualified, u64::from(i))
                )),
            ),
            Some((_, How::Stopped(d))) => Some(d),
            // Of a trace that stopped nothing more is known.
            _ => runs
                .all()
                .find_map(|run| run.stopped.clone())
                .or_else(|| open.then(|| undecided(ctx.cfg, law, runs.all().any(|run| run.tail.full)))),
        };
        let mut asked = ctx.notes.take();
        for step in runs.all().flat_map(|run| &run.steps).filter(|s| law.traced.contains(&s.event.rule)) {
            asked.calls.insert((step.event.rule, !matches!(step.reply, Value::Variant(_, ERR_TAG, _))));
        }
        RunResult { tally: asked, failure, record }
    };
    let like = ctx.others(text(lir, &CheckWhat::Law(l)));
    let start = || {
        let mut ctx = like();
        // It was built before: nobody asks what comes of it now.
        let own = ctx.notes.take();
        let _ = ctx.stand_at(l);
        ctx.notes.take();
        ctx.notes.add(own);
        ctx
    };
    let planned = u32::try_from(points.len()).unwrap_or(u32::MAX);
    let (all, weigh) = (cfg.traces.saturating_add(planned), |d: &Diag| Weight::of(d.code));
    let mut merged = decide(all, cfg.jobs, weigh, start, one);
    for round in 0..ROUNDS {
        if merged.first.is_some() || !merged.tally.in_vain() {
            break;
        }
        let from = all.saturating_add(cfg.traces.saturating_mul(round));
        let more = decide(cfg.traces, cfg.jobs, weigh, start, |ctx: &mut Ctx<'_>, i| one(ctx, from + i));
        merged.tally.add(more.tally);
        merged.first = more.first;
    }
    match merged.first {
        None => passed(merged.digest, merged.tally),
        Some((_, d)) => stopped(d),
    }
}

/// Of a trace after which something goes on for ever: what the law asks for may still come.
/// `is_full`: nobody looked any further, for it holds too much.
fn undecided(cfg: Config, law: &Law, is_full: bool) -> Diag {
    let what = format!("what law {} asks of the time after a trace is neither shown nor ruled out", law.info.name);
    let d = Diag::new(Severity::Failure, "F-BLOCKED", what).with_span(law.body.span);
    if is_full {
        return watched_enough(cfg.kept).into_iter().fold(d, Diag::with_note);
    }
    d.with_note("things went on falling due after it for as long as anybody looks, and something may still change")
}

/// What was seen: of each run every call and what it gave, and the world after the last; each set of the law's other
/// parameters.
fn recorded(lir: &Lir, law: &Law, runs: &Runs<'_>, sets: &[Vec<Value<'_>>]) -> Record {
    let mut record = Record::default();
    for run in runs.all() {
        for step in &run.steps {
            record.line(&format!("{} -> {}", exact(lir, &Value::Event(step.event.clone())), exact(lir, &step.reply)));
        }
        world(lir, run.steps.last().map_or(&run.start, |s| &s.world), &mut record);
    }
    sets.iter().for_each(|set| with(lir, law, set, &mut record));
    record
}

/// The values of the law's parameters beside its traces.
fn with(lir: &Lir, law: &Law, set: &[Value<'_>], record: &mut Record) {
    law.others().zip(set).for_each(|(p, v)| record.value(&p.name, &exact(lir, v)));
}

/// The trace of a point. The first set of the other parameters has what the call was given, each argument for the first
/// parameter that is left and that it is a value of.
fn planned_trace<'l>(ctx: &Ctx<'l>, l: LawId, point: Point, i: u32) -> Result<(Runs<'l>, Vec<Vec<Value<'l>>>), Diag> {
    let law = ctx.lir.law(l);
    let followed = follow(ctx, law, point)?;
    // Not from the seed of the scene, which drew the arguments of the call: these would be the same again.
    let mut rng = Rng::new(seed_for(ctx.cfg.seed, &format!("{}#asked", law.info.qualified), u64::from(i)));
    let drawn = (0..sets(law)).map(|_| other_params(ctx, law, &followed.run, &law.mentions, &mut rng));
    let mut sets = drawn.collect::<Result<Vec<_>, _>>()?;
    if let (Some(first), Some(call)) = (sets.first_mut(), followed.call) {
        let mut m = ctx.machine()?;
        let mut left = call.args;
        for (p, drawn) in law.others().zip(first) {
            if let Some(at) = left.iter().position(|v| matches!(m.conform(v, &p.check, LabelSet::NONE), Ok(None))) {
                *drawn = left.remove(at);
            }
        }
    }
    Ok((Runs { first: followed.run, pair: None }, sets))
}

fn one_trace<'l>(ctx: &Ctx<'l>, l: LawId, i: u32) -> Result<(Runs<'l>, Vec<Vec<Value<'l>>>), Diag> {
    let law = ctx.lir.law(l);
    let seed = seed_for(ctx.cfg.seed, &law.info.qualified, u64::from(i));
    let mut rng = Rng::new(seed);
    let drawn = if law.given.is_empty() && i % 2 == 1 { lawful_world(ctx, l, &mut rng)? } else { None };
    let (start, broke_with) = match drawn {
        Some((world, broke_with)) => (Start::Drawn(world), broke_with),
        None if law.given.is_empty() => (Start::Reached, None),
        None => (Start::Given, None),
    };
    let (first, pair) = generate(ctx, &mut rng, law, i, start)?;
    let sets = match broke_with {
        Some(others) => vec![others],
        None => {
            (0..sets(law)).map(|_| other_params(ctx, law, &first, &law.mentions, &mut rng)).collect::<Result<_, _>>()?
        }
    };
    Ok((Runs { first, pair }, sets))
}

/// A world, and the other parameters with which the law itself cannot be evaluated on it: the trace is judged with these.
type Drawn<'l> = (Vec<Value<'l>>, Option<Vec<Value<'l>>>);

/// A world drawn from the states' declared types on which none of the laws that narrow the starts of `l` is false;
/// `None` when no try gave one.
fn lawful_world<'l>(ctx: &Ctx<'l>, l: LawId, rng: &mut Rng) -> Result<Option<Drawn<'l>>, Diag> {
    let lir = ctx.lir;
    let mut m = ctx.machine()?;
    let initial = m.world.clone();
    for attempt in 0..WORLD_TRIES {
        let rng = &mut Rng::new(rng.next_u64());
        let mut states = Vec::new();
        let mut draw = Draw::new(rng, Around::world(&initial), &lir.law(l).mentions);
        for (s, at_first) in lir.states.iter().zip(&initial) {
            // Nobody owns anything in a world that no call has led to.
            let keeps = s.role != StateRole::Program || attempt > 0 && draw.keeps();
            let drawn = if keeps {
                at_first.clone()
            } else {
                value(&mut m, &mut draw, &s.info.labels, &s.check).map_err(|e| e.into_diag(s.info.span))?
            };
            states.push(drawn);
        }
        match admits(ctx, l, &states, rng)? {
            Admitted::No(_) => {}
            Admitted::Yes(broke_with) => return Ok(Some((states, broke_with))),
        }
    }
    Ok(None)
}

/// What the laws that narrow the starts of a law say of a world.
enum Admitted<'l> {
    /// This one is false of it.
    No(LawId),
    /// With the parameters, if any, with which the law itself cannot be evaluated on it.
    Yes(Option<Vec<Value<'l>>>),
}

/// Asks those laws in their order, each with its sets of parameters; the first `false` ends it.
fn admits<'l>(ctx: &Ctx<'l>, l: LawId, states: &[Value<'l>], rng: &mut Rng) -> Result<Admitted<'l>, Diag> {
    let lir = ctx.lir;
    let alone = TraceRun::at(states.to_vec());
    let mut broke_with = None;
    for under in &lir.law(l).starts_under {
        let asked = lir.law(*under);
        for _ in 0..sets(asked) {
            let others = match other_params(ctx, asked, &alone, &lir.law(l).mentions, rng) {
                Ok(others) => others,
                // Red by its own check, for want of a value: it says nothing of this world.
                Err(_) if *under != l => break,
                Err(d) => return Err(d),
            };
            match ask(ctx, asked, vec![trace(&alone)], &others) {
                None | Some(How::Open) => {}
                Some(How::False) => return Ok(Admitted::No(*under)),
                // Only a clean `false` says no. The law itself is judged on this world; another is red by its own
                // check.
                Some(How::Stopped(_)) if *under == l && broke_with.is_none() => broke_with = Some(others),
                Some(How::Stopped(_)) => {}
            }
        }
    }
    Ok(Admitted::Yes(broke_with))
}

/// How many sets of its other parameters a law is asked with. Without any there is one way to ask.
fn sets(law: &Law) -> usize {
    if law.others().next().is_none() { 1 } else { SETS }
}

/// One set of the parameters beside the traces, drawn after them: one world of the first is in reach of all of them, and
/// the call that led there. `mentions` are those of the law that is checked, also where `law` only narrows its starts.
fn other_params<'l>(
    ctx: &Ctx<'l>,
    law: &'l Law,
    run: &TraceRun<'l>,
    mentions: &'l Mentions,
    rng: &mut Rng,
) -> Result<Vec<Value<'l>>, Diag> {
    let mut out = Vec::new();
    if law.others().next().is_none() {
        return Ok(out);
    }
    let mut m = ctx.machine()?;
    let at = usize::try_from(rng.below(run.steps.len() as u64 + 1)).unwrap_or(0);
    let led = at.checked_sub(1).and_then(|i| run.steps.get(i));
    let world = led.map_or(&run.start, |s| &s.world);
    let around = Around { call: led.map(|s| &*s.event), world: Some(world) };
    let mut draw = Draw::new(rng, around, mentions);
    for p in law.others() {
        out.push(value(&mut m, &mut draw, &p.labels, &p.check).map_err(|e| e.into_diag(law.info.span))?);
    }
    Ok(out)
}
