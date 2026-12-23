//! Laws over random traces, with a shrunk counterexample written as a test. A law without a trace is asked of drawn
//! values, as a property is (`property.rs`).

mod again;
mod paste;
pub(crate) mod render;
mod retold;
mod says;
mod shrink;
mod start;
mod verdict;

use crate::counterexample::{BrokenTrace, Counterexample, Ended};
use crate::faults::{self, Point, points};
use crate::found::Found;
use crate::report::{Calls, Traces};
use crate::scenario::{Ctx, Run};
use crate::trace::{Choice, Moves, TraceRun, generate};
pub(crate) use again::again;
pub use retold::{Retold, RetoldStep, retold};
pub(crate) use says::{says, says_of_values};
use shrink::shrink;
use spec_lang_diag::{Diag, Severity};
use spec_lang_engine::display::show;
use spec_lang_engine::world::RunState;
use spec_lang_engine::{Value, World};
use spec_lang_ir::laws::{narrowing, whole_decides};
use spec_lang_ir::*;
use spec_lang_world::parallel::{RunResult, decide};
use spec_lang_world::{Record, Rng, Weight, seed_for};
use start::{Admitted, admits, lawful_world, other_params, sets, with_arguments};
use std::collections::BTreeSet;
pub(crate) use verdict::claim;
use verdict::{Break, How, is_open, judge};

/// A law, and what its form says of how to judge it.
pub(crate) struct Law<'p> {
    pub(crate) id: LawId,
    pub(crate) decl: &'p LawDecl,
    /// What may happen in its traces.
    pub(crate) moves: Moves,
    /// A trace on which it holds is one on every prefix of which it holds.
    whole_decides: bool,
    /// The laws whose `false` on a drawn world keeps a trace from starting there; itself among them when what it says
    /// of single states is assumed before each step.
    starts_under: Vec<LawId>,
    mentions: Mentions,
}

impl<'p> Law<'p> {
    /// `None` for a law without a trace.
    pub(crate) fn new(prog: &'p Program, id: LawId) -> Option<Self> {
        let decl = prog.law(id);
        let (_, traced) = decl.trace()?;
        let moves = Moves::of(prog, traced).judged_by(prog, id);
        let (whole_decides, mentions) = (whole_decides(prog, id), mentions(prog, DeclRef::Law(id)));
        Some(Law { id, decl, moves, whole_decides, starts_under: narrowing(prog, id), mentions })
    }

    /// Whether no trace starts where the law itself is false.
    fn assumed_at_the_start(&self) -> bool {
        self.starts_under.contains(&self.id)
    }
}

/// The law's other parameters, by name.
type Others = Vec<(String, Value)>;

/// The world of a law's `@given`, once for the check: it can be built, and no law that speaks of it is false of it.
fn given(ctx: &mut Ctx<'_>, law: &Law<'_>) -> Result<(), Ended> {
    let Some(item) = law.decl.given.first() else { return Ok(()) };
    let decl = ctx.prog.qualified(&law.decl.info);
    let it = ctx.given_of_law(law.id).map_err(|run| match run {
        Run::Fail(d) | Run::Blocked(d) => Ended::stopped(d),
        Run::Pass { .. } | Run::Refused(..) => Ended::stopped(Diag::unsupported(item.span(), "this `@given`")),
    })?;
    if let Admitted::No(by) = admits(ctx, law, &it.world, &mut Rng::new(0)).map_err(Ended::stopped)? {
        let what = format!("law `{}` is false of the world this `@given` makes", ctx.prog.law(by).info.name);
        let at = ctx.prog.location(ctx.prog.law(by).info.name_span);
        let d = Diag::error("E-WORLD", item.span(), what).with_decl(decl).with_note(format!("the law stands at {at}"));
        return Err(Ended::stopped(d));
    }
    if let Some(task) = waits_unseen(ctx.prog, law, &it.world) {
        let (task, name) = (&ctx.prog.rule(task).info.name, &law.decl.info.name);
        let d =
            Diag::error("E-OPEN", item.span(), format!("`{task}` waits in this world, and `{name}` does not trace it"));
        let d = d.with_alternative("it goes on in the traces", Vec::new()).with_alternative("it is over", Vec::new());
        return Err(Ended::stopped(d.with_decl(decl).with_note(format!(
            "it goes on: `{task}` in the `Trace[..]` of the law; it is over: `tasks.drain();` in the test that starts it"
        ))));
    }
    // The draws of a trace from such a world are not built.
    Err(Ended::stopped(Diag::unsupported(item.span(), "a trace from the `@given` of a law").with_decl(decl)))
}

/// A task with a run under way in `world` whose steps no trace of the law can have: neither the law nor what it traces
/// names it.
fn waits_unseen(p: &Program, law: &Law<'_>, world: &World) -> Option<RuleId> {
    let (_, traced) = law.decl.trace()?;
    let seen = p.caused_by(traced);
    let live = world.flight.runs.iter().filter(|(_, run)| matches!(run.state, RunState::Live));
    live.map(|(key, _)| key.task).find(|task| !seen.contains(task))
}

/// Check a law over traces; `counted` says what was judged.
pub(crate) fn run_law(ctx: &mut Ctx<'_>, l: LawId, counted: &mut Traces) -> Ended {
    let (program, prog, cfg) = (ctx.program, ctx.prog, ctx.cfg);
    let Some(law) = Law::new(prog, l) else {
        let info = &prog.law(l).info;
        let d = Diag::error("E-TYPE-MISMATCH", info.span, "a law needs a Trace parameter");
        return Ended::stopped(d.with_decl(prog.qualified(info)));
    };
    if let Err(ended) = given(ctx, &law) {
        return ended;
    }
    ctx.study(&law.mentions);
    let points = points(ctx, &law);
    let one = |ctx: &mut Ctx<'_>, i| {
        let watch = ctx.watched.by.clone();
        // The law may be asked while a start is looked for. Only a trace that counts meets its premises.
        let t = match watch.apart(|| trace_of(ctx, &law, &points, i)) {
            Ok(t) => t,
            Err(d) => return RunResult { tally: Traces::default(), failure: Some(Failure::Stopped(d)), record: None },
        };
        let record = ctx.cfg.digests.then(|| t.record(ctx));
        let (judged, came) = watch.alone(watch.text(), || t.judge(ctx, &law));
        watch.add(if let Judged::Dropped = judged { came.but(watch.text()) } else { came });
        let (judged, refused_by, failure) = match judged {
            Judged::Dropped => (Traces::default(), BTreeSet::from([law.id]), None),
            Judged::Broke(set, b) => (t.tally(ctx.prog, &law), t.refused_by, Some(Failure::Law(set, b.how.weight()))),
            // Of a trace that stopped nothing more is known.
            Judged::Held => {
                let stopped = t.run.stopped.clone().or_else(|| t.is_open(ctx, &law).then(|| undecided(&law)));
                let stopped = stopped.map(|d| Failure::Stopped(d.with_note(t.at())));
                (t.tally(ctx.prog, &law), t.refused_by, stopped)
            }
        };
        let refused_by = refused_by.into_iter().map(|l| ctx.prog.qualified(&ctx.prog.law(l).info)).collect();
        let tally = Traces { refused_by, ..judged };
        RunResult { tally, failure, record }
    };
    let together = ctx.together();
    let start = || Ctx::watching(program, cfg, &together).studied(&law.mentions);
    let planned = u32::try_from(points.len()).unwrap_or(u32::MAX);
    let merged = decide(cfg.traces.saturating_add(planned), cfg.jobs, Failure::weight, start, one);
    *counted = merged.tally;
    match merged.first {
        None => Ended::pass(merged.digest),
        Some((_, Failure::Stopped(d))) => Ended::stopped(d.in_decl(&prog.qualified(&law.decl.info))),
        // Run that trace again here, where its values can live, and shrink it.
        Some((i, Failure::Law(set, _))) => match trace_of(ctx, &law, &points, i) {
            Ok(mut t) => {
                let of = match t.point {
                    Some(point) => format!("trace {} of {planned} with a fault ({})", i - cfg.traces, point.text()),
                    None => format!("trace {i} of {}", cfg.traces),
                };
                let how = format!("{of}, seed {} (base seed {})", t.seed, cfg.seed);
                let from = t.run.prefix.len() + t.run.steps.len();
                let end = if cfg.verdict_only { as_drawn } else { broken };
                end(ctx, &law, t.run, t.sets.swap_remove(set), how, from)
            }
            Err(d) => Ended::stopped(d),
        },
    }
}

/// Of a trace after which something goes on for ever: what the law asks for may still come, so it is neither shown nor
/// ruled out.
fn undecided(law: &Law<'_>) -> Diag {
    let what = format!("what law {} asks of the time after a trace is neither shown nor ruled out", law.decl.info.name);
    Diag::new(Severity::Failure, "F-BLOCKED", what)
        .with_span(law.decl.body.span)
        .with_note("things went on falling due after it for as long as anybody looks, and something may still change")
        .with_note("where that is a timer that never rests, say by when it has to be so: `t.within(d, ..)`")
}

/// How the check of a law ends on a run that breaks it: with that run, shrunk. `how` says which run it is, `from` how
/// many calls it had when it was found.
pub(crate) fn broken(ctx: &Ctx<'_>, law: &Law<'_>, run: TraceRun, others: Others, how: String, from: usize) -> Ended {
    let Some(first) = judge(ctx, law, &run.trace(), &others) else { return Ended::pass(None) };
    let (run, broke) = shrink(ctx, law, run, &others, first);
    shown(ctx, law, run, others, &broke, how, from)
}

/// How it ends on a run that nobody will read: in a few words, with the run as it was drawn.
fn as_drawn(ctx: &Ctx<'_>, law: &Law<'_>, run: TraceRun, others: Others, how: String, from: usize) -> Ended {
    let Some(broke) = judge(ctx, law, &run.trace(), &others) else { return Ended::pass(None) };
    let info = &law.decl.info;
    let d = Diag::new(Severity::Failure, "F-LAW", format!("law {} is false on {how}", info.name));
    let d = d.with_span(law.decl.body.span).in_decl(&ctx.prog.qualified(info));
    Ended::broken_by(d, Found { case: Counterexample::Trace(BrokenTrace::of(run, others, broke.at)), how, from })
}

/// How it ends on a run that is as small as it gets, and that `broke` says breaks it.
fn shown(
    ctx: &Ctx<'_>,
    law: &Law<'_>,
    run: TraceRun,
    others: Others,
    broke: &Break,
    how: String,
    from: usize,
) -> Ended {
    let mut d = render::counterexample(ctx, law, &run, &others, broke, from);
    if let (How::False, Some(w)) = (&broke.how, &run.start) {
        d = crate::missing::offer(ctx, law.id, w, d);
    }
    let d = d.in_decl(&ctx.prog.qualified(&law.decl.info)).with_note(how.clone());
    Ended::broken_by(d, Found { case: Counterexample::Trace(BrokenTrace::of(run, others, broke.at)), how, from })
}

/// Whether what breaks the law is only that it does not hold of a drawn world, where it is assumed: no trace starts
/// there. An error is never that: it is the law's own.
fn never_allowed(law: &Law<'_>, run: &TraceRun, found: &Break) -> bool {
    run.start.is_some() && law.assumed_at_the_start() && found.at == 0 && matches!(found.how, How::False)
}

/// Why a trace did not hold. Values stay on their thread; a trace that breaks the law is run again from its number on
/// the calling thread.
enum Failure {
    /// The trace has no start, or no end that the law could be asked about.
    Stopped(Diag),
    /// With this set of parameters it does not hold.
    Law(usize, Weight),
}

impl Failure {
    fn weight(&self) -> Weight {
        match self {
            Failure::Stopped(d) => Weight::of(d.code),
            Failure::Law(_, weight) => *weight,
        }
    }
}

/// What a trace says of its law.
enum Judged {
    /// It started from a world the law does not allow, and says nothing.
    Dropped,
    Held,
    /// Of the sets of parameters that break the law the heaviest, then the first.
    Broke(usize, Break),
}

/// One generated trace, and the sets of the law's other parameters it is judged with.
struct OneTrace {
    /// The laws that were false of the worlds drawn for its start, when none was left.
    refused_by: BTreeSet<LawId>,
    run: TraceRun,
    sets: Vec<Others>,
    index: u32,
    seed: u64,
    /// What was planned to go wrong in it.
    point: Option<Point>,
}

impl OneTrace {
    /// Each call and what it gave, the world after the last, the other parameters.
    fn record(&self, ctx: &Ctx<'_>) -> Record {
        let prog = ctx.prog;
        let mut record = Record::default();
        for (event, reply) in &self.run.steps {
            record.line(&format!("{} -> {}", show(prog, &Value::Event(event.clone())), show(prog, reply)));
        }
        for (state, v) in prog.states.iter().zip(self.run.worlds.last().iter().flat_map(|w| &w.states)) {
            record.value(&prog.qualified(&state.info), &show(prog, v));
        }
        for (name, v) in self.sets.iter().flatten() {
            record.value(name, &show(prog, v));
        }
        record
    }

    /// The law with every set of parameters. The start was drawn before them: where one refutes it, that world was never
    /// allowed, and nothing that came of it counts.
    fn judge(&self, ctx: &Ctx<'_>, law: &Law<'_>) -> Judged {
        let trace = self.run.trace();
        let mut worst: Option<(usize, Break)> = None;
        for (set, others) in self.sets.iter().enumerate() {
            let Some(found) = judge(ctx, law, &trace, others) else { continue };
            if never_allowed(law, &self.run, &found) {
                return Judged::Dropped;
            }
            if worst.as_ref().is_none_or(|(_, w)| w.how.weight() < found.how.weight()) {
                worst = Some((set, found));
            }
        }
        worst.map_or(Judged::Held, |(set, found)| Judged::Broke(set, found))
    }

    /// With one of the sets the trace neither shows nor rules out what the law asks of the time after it.
    fn is_open(&self, ctx: &Ctx<'_>, law: &Law<'_>) -> bool {
        law.moves.ahead.is_some() && self.sets.iter().any(|others| is_open(ctx, law, &self.run.trace(), others))
    }

    fn tally(&self, prog: &Program, law: &Law<'_>) -> Traces {
        let named = law.decl.trace().map(|(_, set)| &set.rules[..]).unwrap_or_default();
        let calls = named.iter().map(|r| self.calls_of(*r, prog.rule(*r))).collect();
        if self.point.is_some() {
            return Traces { calls, faults: 1, ..Traces::default() };
        }
        Traces { calls, ..Traces::one(self.run.steps.len(), self.run.start.is_some()) }
    }

    /// What came of the steps of one rule.
    fn calls_of(&self, r: RuleId, rule: &RuleDecl) -> Calls {
        let clauses: Vec<&str> = rule.clauses().map(|(_, g)| g.error.error.name.as_str()).collect();
        let mut calls = Calls { accepted: 0, refused: vec![0; clauses.len() + 1] };
        for (_, reply) in self.run.steps.iter().filter(|(e, _)| e.rule() == Some(r)) {
            let refusal = if let Value::Variant(_, _, held) = reply { held.first() } else { None };
            let Some(Value::Failure(f)) = refusal else {
                calls.accepted += 1;
                continue;
            };
            let at = clauses.iter().position(|name| *name == f.name).unwrap_or(clauses.len());
            calls.refused[at] += 1;
        }
        calls
    }

    fn at(&self) -> String {
        match self.point {
            Some(point) => format!("a trace with a fault ({}), seed {}", point.text(), self.seed),
            None => format!("trace {}, seed {}", self.index, self.seed),
        }
    }
}

/// Trace number `i` of the check of a law: the drawn ones, then those of `points`.
fn trace_of(ctx: &Ctx<'_>, law: &Law<'_>, points: &[Point], i: u32) -> Result<OneTrace, Diag> {
    let planned = i.checked_sub(ctx.cfg.traces).and_then(|at| points.get(at as usize));
    planned.map_or_else(|| one_trace(ctx, law, i), |point| planned_trace(ctx, law, *point, i))
}

/// The trace of a point. The first set of the other parameters has what the call was given, wherever it fits.
fn planned_trace(ctx: &Ctx<'_>, law: &Law<'_>, point: Point, index: u32) -> Result<OneTrace, Diag> {
    let (seed, decl) = (faults::seed(ctx, law, point), ctx.prog.qualified(&law.decl.info));
    let run = faults::run(ctx, law, point).map_err(|d| d.in_decl(&decl))?;
    let mut rng = Rng::new(seed);
    let drawn = (0..sets(law.decl)).map(|_| other_params(ctx, law.decl, &run, &mut rng));
    let mut sets = drawn.collect::<Result<Vec<_>, _>>().map_err(|d| d.in_decl(&decl))?;
    if let (Some(first), Some(call)) = (sets.first_mut(), run.after.choices().iter().find_map(Choice::call)) {
        *first = with_arguments(ctx, law.decl, std::mem::take(first), &call.args);
    }
    Ok(OneTrace { refused_by: BTreeSet::new(), run, sets, index, seed, point: Some(point) })
}

/// Trace number `i` of a law: a pure function of the base seed, the law's name and `i`. Odd traces start from a random
/// lawful world, unless [`Config::reached_only`], even ones from a reached one.
fn one_trace(ctx: &Ctx<'_>, law: &Law<'_>, i: u32) -> Result<OneTrace, Diag> {
    let decl = ctx.prog.qualified(&law.decl.info);
    let seed = seed_for(ctx.cfg.seed, &decl, u64::from(i));
    let mut rng = Rng::new(seed);
    let (mut start, mut broke_with, mut refused_by) = (None, None, BTreeSet::new());
    if i % 2 == 1 && !ctx.cfg.reached_only {
        match lawful_world(ctx, law, &mut rng).map_err(|d| d.in_decl(&decl))? {
            Ok(drawn) => (start, broke_with) = (Some(drawn.world), drawn.broke_with),
            Err(laws) => refused_by = laws,
        }
    }
    let world = seed_for(ctx.cfg.seed, &format!("{decl}#world"), u64::from(i));
    let run = generate(ctx, &mut rng, &law.moves, start, world)
        .map_err(|d| d.in_decl(&decl).with_note(format!("trace {i}, seed {seed}")))?;
    let sets = match broke_with {
        Some(others) => vec![others],
        None => (0..sets(law.decl))
            .map(|_| other_params(ctx, law.decl, &run, &mut rng))
            .collect::<Result<_, _>>()
            .map_err(|d| d.in_decl(&decl))?,
    };
    Ok(OneTrace { refused_by, run, sets, index: i, seed, point: None })
}

/// What trace number `i` of a law saw.
#[cfg(test)]
pub(crate) fn first_records(
    program: &spec_lang_types::Checked,
    cfg: spec_lang_world::Config,
    l: LawId,
    i: u32,
) -> Record {
    let law = Law::new(&program.prog, l).unwrap();
    let ctx = Ctx::new(program, cfg).studied(&law.mentions);
    one_trace(&ctx, &law, i).unwrap().record(&ctx)
}

#[cfg(test)]
mod tests {
    use super::*;
    use spec_lang_types::Checked;
    use spec_lang_world::Config;

    const RULES: &str = "
        state n: Int = 0;
        rule up(k: 0..=9) = { n = n + k; }
        rule down(k: 0..=9) = { n = n - k; }
        fn below(x: Int) -> Bool = foreign c \"f\";
    ";

    fn program(laws: &str) -> Checked {
        let texts = vec![("m".into(), "m.slg".into(), format!("{RULES}{laws}"))];
        Checked::typed(spec_lang_ir::load_sources(texts).unwrap_or_else(|f| panic!("{}", f.render()))).unwrap()
    }

    /// Where each of 60 drawn traces breaks the law, and with what, asked of the whole first or only of the prefixes.
    fn breaks(p: &Checked, l: LawId, whole_decides: bool) -> Vec<Option<(usize, String)>> {
        let ctx = Ctx::new(p, Config { steps: 12, ..Config::default() });
        let law = Law { whole_decides, ..Law::new(&p.prog, l).unwrap() };
        let of = |i| {
            let t = one_trace(&ctx, &law, i).unwrap();
            judge(&ctx, &law, &t.run.trace(), &t.sets[0]).map(|b| match b.how {
                How::False => (b.at, "false".to_string()),
                How::Stopped(d) => (b.at, format!("{}: {}", d.code, d.message)),
            })
        };
        (0..60).map(of).collect()
    }

    fn agree(p: &Checked, l: LawId) -> bool {
        breaks(p, l, true) == breaks(p, l, false)
    }

    /// Every law of the form, whatever is asked of a step and of a state: true, false after some steps, without an
    /// answer, at a hole, at a foreign body, alone and joined.
    #[test]
    fn the_whole_trace_decides_what_its_prefixes_decide() {
        let steps = ["true", "s.after.n < 20", "s.event.k != 7", "?later", "[1][s.event.k] == 1", "below(s.event.k)"];
        let states = ["true", "w.n > -20", "w.n mod 7 != 3", "?later or w.n < 5", "[1, 2, 3][w.n.abs()] > 0"];
        let each_step = steps.map(|p| format!("t.steps.all(s => {p})"));
        let each_state = states.map(|p| format!("t.states.all(w => {p})"));
        let mut bodies: Vec<String> = each_step.iter().chain(&each_state).cloned().collect();
        bodies.extend(
            each_step
                .iter()
                .flat_map(|a| each_state.iter().flat_map(move |b| [format!("{a} and {b}"), format!("{b} and {a}")])),
        );
        let laws: Vec<String> =
            bodies.iter().enumerate().map(|(i, b)| format!("law l{i}(t: Trace[up | down]) = {b};")).collect();
        let p = program(&laws.join("\n"));
        let (mut held, mut broke) = (0, 0);
        for (i, body) in bodies.iter().enumerate() {
            let l = LawId(u32::try_from(i).unwrap());
            assert!(whole_decides(&p.prog, l), "{body}");
            assert!(agree(&p, l), "{body}");
            let found = breaks(&p, l, true);
            held += found.iter().filter(|b| b.is_none()).count();
            broke += found.iter().filter(|b| b.as_ref().is_some_and(|(at, _)| *at > 0)).count();
        }
        assert!(held > 300 && broke > 300, "{held} traces held and {broke} broke after a step");
    }

    /// The laws the form leaves out are left out for a reason.
    #[test]
    fn a_law_of_another_form_is_not_decided_by_the_whole() {
        for body in ["t.steps.size != 5", "t.steps.all(s => t.steps.size > 3)", "t.steps.any(s => s.event.k > 5)"] {
            let p = program(&format!("law l(t: Trace[up]) = {body};"));
            assert!(!whole_decides(&p.prog, LawId(0)), "{body}");
            assert!(!agree(&p, LawId(0)), "{body}");
        }
    }
}
