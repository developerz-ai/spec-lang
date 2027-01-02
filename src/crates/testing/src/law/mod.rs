//! Laws over random traces, with a shrunk counterexample written as a test. A law without a trace is asked of drawn
//! values, as a property is (`property.rs`).

mod again;
mod paste;
pub(crate) mod render;
mod replays;
mod retold;
mod runs;
mod says;
mod shrink;
mod start;
mod survey;
mod verdict;

use crate::counterexample::{Broke, Ended, SLOW, Says};
use crate::drawn::{Drawn, Question};
use crate::faults::{self, Point, points};
use crate::found::Found;
use crate::plan::Check;
use crate::premises::premises;
use crate::report::{Begun, Calls, Pairs, Traces};
use crate::scenario::{Ctx, Run};
use crate::trace::{Choice, Moves, Next, Pair, Start, TraceRun, generate, is_close, stops_on_the_way};
use crate::watched::Together;
pub(crate) use again::{again, run_with};
pub use retold::{Retold, RetoldStep, retold};
use runs::{Places, Runs};
pub(crate) use says::{says, says_of_values};
use shrink::{shrink, shrink_stopped};
use spec_lang_diag::{Diag, Edit, Severity};
use spec_lang_engine::display::exact;
use spec_lang_engine::watch::{Came, Place, place};
use spec_lang_engine::world::RunState;
use spec_lang_engine::{Value, World};
use spec_lang_ir::laws::{narrowing, whole_decides};
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use spec_lang_world::kept::watched_enough;
use spec_lang_world::parallel::{Merged, RunResult, decide};
use spec_lang_world::{Record, Rng, Weight, seed_for};
use start::{Admitted, Begins, admits, began, lawful_world, other_params, sets, with_arguments};
use std::collections::BTreeSet;
use std::ops::Range;
pub use survey::{Asks, Said, Seen, Survey};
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
    /// Of a law that compares two runs what it waits for, in its own text.
    premises: Vec<Place>,
    mentions: Mentions,
}

impl<'p> Law<'p> {
    /// `None` for a law without a trace.
    pub(crate) fn new(prog: &'p Program, id: LawId) -> Option<Self> {
        let decl = prog.law(id);
        let moves = Moves::of_law(prog, id)?;
        let (whole_decides, mentions) = (whole_decides(prog, id), mentions(prog, DeclRef::Law(id)));
        let premises = if decl.is_of_pairs() { premises(prog, Check::Law(id)) } else { Vec::new() };
        let premises = premises.into_iter().map(|q| place(q.at)).collect();
        Some(Law { id, decl, moves, whole_decides, starts_under: narrowing(prog, id), premises, mentions })
    }

    /// What it calls the two traces that it compares.
    fn names(&self) -> [&'p str; 2] {
        let mut names = self.decl.traces().map(|(i, _)| self.decl.params[i].name.as_str());
        [names.next().unwrap_or_default(), names.next().unwrap_or_default()]
    }

    /// One trace, or one pair, that it was judged on.
    fn judged(&self, prog: &Program, runs: &Runs) -> Traces {
        let start = &runs.first().start;
        Traces {
            judged: 1,
            steps: u32::try_from(runs.steps()).unwrap_or(u32::MAX),
            lasted: runs.lasted(),
            lawful: u32::from(start.drawn().is_some()),
            given: matches!(start, Start::Given).then(|| render::given_text(prog, self.decl)),
            ..Traces::default()
        }
    }

    /// Whether no trace starts where the law itself is false.
    fn assumed_at_the_start(&self) -> bool {
        self.starts_under.contains(&self.id)
    }
}

/// The law's other parameters, by name.
type Others = Vec<(String, Value)>;

const ANY_VALUE: &str = "a call brings any value of its parameters' types: a narrower one, `n: 1..=9`, or a `@guard` \
                         keeps out what the rule cannot take";

/// The world of a law's `@given`, for its traces to start from: it can be built, and no law that speaks of it is false
/// of it.
fn given(ctx: &mut Ctx<'_>, law: &Law<'_>) -> Result<(), Box<Diag>> {
    let Some(item) = law.decl.given.first() else { return Ok(()) };
    let decl = ctx.prog.qualified(&law.decl.info);
    let it = ctx.given_of_law(law.id).map_err(|run| match run {
        Run::Fail(d) | Run::Blocked(d) => Box::new(d),
        Run::Pass { .. } | Run::Refused(..) => Box::new(Diag::unsupported(item.span(), "this `@given`")),
    })?;
    if let Admitted::No(by) =
        admits(ctx, &law.starts_under, Some(law.id), &it.world, &mut Rng::new(0)).map_err(Box::new)?
    {
        let what = format!("law `{}` is false of the world this `@given` makes", ctx.prog.law(by).info.name);
        let at = ctx.prog.location(ctx.prog.law(by).info.name_span);
        let d = Diag::error("E-WORLD", item.span(), what).with_decl(decl).with_note(format!("the law stands at {at}"));
        return Err(Box::new(d));
    }
    if let Some(waits) = waits_unseen(ctx.prog, law, &it.world) {
        let (task, name) = (&ctx.prog.rule(waits).info.name, &law.decl.info.name);
        let d =
            Diag::error("E-OPEN", item.span(), format!("`{task}` waits in this world, and `{name}` does not trace it"));
        let d = d
            .with_alternative("it goes on in the traces", traces_too(ctx.prog, law.decl, waits))
            .with_alternative("it is over", drains(ctx.prog, law.decl));
        return Err(Box::new(d.with_decl(decl).with_note(format!(
            "it goes on: `{task}` in the `Trace[..]` of the law; it is over: `tasks.drain();` in the test that starts it"
        ))));
    }
    ctx.start_at(law.id, it);
    Ok(())
}

/// `task` in each `Trace[..]` of the law. None where the law's module has no name for it.
fn traces_too(p: &Program, law: &LawDecl, task: RuleId) -> Vec<Edit> {
    let Some(name) = p.name_in(law.info.module, DeclRef::Rule(task)) else { return Vec::new() };
    let traces = law.traces().filter_map(|(i, _)| {
        let of = law.params[i].span;
        let end = of.lo + u32::try_from(p.snippet(of).rfind(']')?).ok()?;
        Some(Edit { span: Span::new(of.file, end, end), text: format!(" | {name}") })
    });
    traces.collect()
}

/// `tasks.drain();` at the end of the one test that the world comes from.
fn drains(p: &Program, law: &LawDecl) -> Vec<Edit> {
    let tests: Vec<&TestDecl> = law
        .given
        .iter()
        .filter_map(|g| if let Given::Test { test, .. } = g { Some(p.test(*test)) } else { None })
        .collect();
    let [test] = tests[..] else { return Vec::new() };
    // What a test gives is said at its end, and nothing runs behind that.
    let end = test.info.span.hi.checked_sub(1).filter(|_| test.result.is_none());
    let edit = |end| Edit { span: Span::new(test.info.span.file, end, end), text: "  tasks.drain();\n".to_string() };
    end.map(edit).into_iter().collect()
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
    match OverTraces::of(ctx, l) {
        Ok(asks) => Drawn::of(ctx, asks).run(ctx, counted),
        Err(d) => Ended::stopped(*d),
    }
}

/// A law, and the traces that it is asked of: the drawn ones, then those with a fault.
pub(crate) struct OverTraces<'p> {
    law: Law<'p>,
    /// Which of the rules that the law names its traces call, by their place: timers and listeners run by themselves.
    called: Vec<usize>,
    /// How many are drawn.
    traces: u32,
    points: Vec<Point>,
}

impl<'p> OverTraces<'p> {
    /// Its `@given` world is there and allowed, and `ctx` stands at it. The error is how the check ends without a trace.
    pub(crate) fn of(ctx: &mut Ctx<'p>, l: LawId) -> Result<Self, Box<Diag>> {
        let Some(law) = Law::new(ctx.prog, l) else {
            let info = &ctx.prog.law(l).info;
            let d = Diag::error("E-TYPE-MISMATCH", info.span, "a law needs a Trace parameter");
            return Err(Box::new(d.with_decl(ctx.prog.qualified(info))));
        };
        // The laws that are asked about a `@given` world are asked with what this one mentions too.
        ctx.study(&law.mentions);
        given(ctx, &law)?;
        let points = points(ctx, &law);
        let called = law.decl.trace().map_or_else(Vec::new, |(_, set)| {
            let called = laws::called(ctx.prog, set);
            (0..).zip(&set.rules).filter(|(_, r)| called.contains(r)).map(|(at, _)| at).collect()
        });
        Ok(OverTraces { law, called, traces: ctx.cfg.traces, points })
    }
}

impl<'p> Question<'p> for OverTraces<'p> {
    type Failure = Failure;
    type Tally = Traces;

    fn size(&self) -> u32 {
        self.traces.saturating_add(u32::try_from(self.points.len()).unwrap_or(u32::MAX))
    }

    fn goes_on(&self, tally: &mut Traces, more: Range<u32>) -> bool {
        let is_in_vain = self.called.iter().filter_map(|at| tally.calls.get(*at)).any(Calls::all_refused);
        if is_in_vain {
            tally.begun.goes_on(more);
        }
        is_in_vain
    }

    fn prepare(&self, ctx: &mut Ctx<'p>) {
        ctx.study(&self.law.mentions);
        ctx.stand_at(self.law.id);
    }

    fn one(&self, ctx: &mut Ctx<'p>, i: u32) -> RunResult<Failure, Traces> {
        let law = &self.law;
        let watch = ctx.watched.by.clone();
        // The law may be asked while a start is looked for. Only a trace that counts meets its premises.
        let t = match watch.apart(|| trace_of(ctx, law, &self.points, i)) {
            Ok(t) => t,
            Err(d) => return RunResult { tally: Traces::default(), failure: Some(Failure::Stopped(d)), record: None },
        };
        let begun = t.begun.clone();
        let record = ctx.cfg.digests.then(|| t.record(ctx));
        let (judged, came) = watch.alone(watch.text(), || t.judge(ctx, law));
        let tally = |t: &OneTrace| t.tally(ctx.prog, law, &came);
        let (judged, refused_by, failure) = match judged {
            Judged::Dropped => (Traces::default(), BTreeSet::from([law.id]), None),
            Judged::Broke(set, b) => (tally(&t), t.refused_by, Some(Failure::Law(set, b.how.weight()))),
            // Of a trace that stopped nothing more is known.
            Judged::Held => {
                let stopped =
                    t.runs.stopped().cloned().or_else(|| t.is_open(ctx, law).then(|| undecided(ctx, law, &t.runs)));
                let stopped = stopped.map(|d| Failure::Stopped(d.with_note(t.at())));
                (tally(&t), t.refused_by, stopped)
            }
        };
        watch.add(if judged.judged == 0 { came.but(watch.text()) } else { came });
        let run = t.runs.first();
        run.worlds.last().into_iter().for_each(|world| watch.held(&world.states));
        run.steps.iter().for_each(|(event, _)| watch.held(&event.args));
        let refused_by = refused_by.into_iter().map(|l| ctx.prog.qualified(&ctx.prog.law(l).info)).collect();
        let tally = Traces { refused_by, begun, ..judged };
        RunResult { tally, failure, record }
    }

    fn weigh(failure: &Failure) -> Weight {
        failure.weight()
    }

    fn end(&self, ctx: &mut Ctx<'p>, merged: Merged<Failure, Traces>, counted: &mut Traces, says: Says<'_>) -> Ended {
        let (law, points, cfg) = (&self.law, &self.points, ctx.cfg);
        *counted = merged.tally;
        let Some((i, failure)) = merged.first else { return Ended::pass(merged.digest) };
        self.prepare(ctx);
        let set = match failure {
            Failure::Stopped(d) => {
                // What is only blocked is no smaller for being shorter.
                let is_made_small = d.severity == Severity::Error && !cfg.verdict_only;
                let small = is_made_small.then(|| stops_sooner(ctx, law, points, i, says));
                let d = small.flatten().unwrap_or(d);
                return Ended::stopped(d.in_decl(&ctx.prog.qualified(&law.decl.info)));
            }
            Failure::Law(set, _) => set,
        };
        let (drawn, made) = ctx.watched.by.metered(|| trace_of(ctx, law, points, i));
        match drawn {
            Ok(mut t) => {
                let of = match t.point {
                    Some(point) => {
                        format!("trace {} of {} with a fault ({})", i - cfg.traces, points.len(), point.text())
                    }
                    None if i < cfg.traces => format!("trace {i} of {}", cfg.traces),
                    None => format!("trace {} of those it went on with", i - self.size()),
                };
                let how = format!("{of}, seed {} (base seed {})", t.seed, cfg.seed);
                let (from, others) = (t.runs.size(), t.sets.swap_remove(set));
                let case = Breaking { runs: t.runs, others, how, from, steps: made.steps };
                if cfg.verdict_only { as_drawn(ctx, law, case) } else { broken(ctx, law, case, says) }
            }
            Err(d) => Ended::stopped(d),
        }
    }
}

/// Of a trace after which something goes on for ever: what the law asks for may still come, so it is neither shown nor
/// ruled out.
fn undecided(ctx: &Ctx<'_>, law: &Law<'_>, runs: &Runs) -> Diag {
    let what = format!("what law {} asks of the time after a trace is neither shown nor ruled out", law.decl.info.name);
    let d = Diag::new(Severity::Failure, "F-BLOCKED", what).with_span(law.decl.body.span);
    if runs.all().any(|run| run.tail.full) {
        return watched_enough(ctx.cfg.kept).into_iter().fold(d, Diag::with_note);
    }
    d.with_note("things went on falling due after it for as long as anybody looks, and something may still change")
        .with_note("where that is a timer that never rests, say by when it has to be so: `t.within(d, ..)`")
}

/// What breaks a law.
struct Breaking {
    runs: Runs,
    /// The law's other parameters.
    others: Others,
    /// Which trace it is.
    how: String,
    /// How many calls it had when it was found.
    from: usize,
    /// The evaluation steps that making it took.
    steps: u64,
}

/// How the check of a law ends on what breaks it: with that, shrunk. Where it takes long, `says` hears of it before.
fn broken(ctx: &Ctx<'_>, law: &Law<'_>, case: Breaking, says: Says<'_>) -> Ended {
    let Breaking { runs, others, how, from, steps } = case;
    let (first, judged) = ctx.watched.by.metered(|| judge(ctx, law, &runs.places(), &others));
    let Some(first) = first else { return Ended::stopped(two_answers(ctx, law, &how)) };
    if steps + judged.steps >= SLOW && first.how.weight() == Weight::Failed {
        let stopped = first.how.clone().stopped().map(|d| d.in_decl(&ctx.prog.qualified(&law.decl.info)));
        let diag = stopped.unwrap_or_else(|| in_few_words(ctx, law, &how));
        says(Broke { on: how.clone(), calls: Some(runs.size()), diag });
    }
    let (runs, broke) = shrink(ctx, law, runs, &others, first);
    shown(ctx, law, Breaking { runs, others, how, from, steps }, &broke)
}

/// Of a run that broke the law, and holds when it is made again: nothing is known of the law then, and least of all that
/// it holds.
fn two_answers(ctx: &Ctx<'_>, law: &Law<'_>, how: &str) -> Diag {
    let info = &law.decl.info;
    let what =
        format!("law {} is false on {how}, and holds when that is run again, a bug of the interpreter", info.name);
    Diag::error("E-RUNTIME", law.decl.body.span, what)
        .with_note("one run has one answer, whatever the program is: please report it with the program")
        .in_decl(&ctx.prog.qualified(info))
}

/// How it ends on a run that nobody will read: in a few words, with the run as it was drawn.
fn as_drawn(ctx: &Ctx<'_>, law: &Law<'_>, case: Breaking) -> Ended {
    let Breaking { runs, others, how, from, .. } = case;
    let Some(broke) = judge(ctx, law, &runs.places(), &others) else {
        return Ended::stopped(two_answers(ctx, law, &how));
    };
    let d = in_few_words(ctx, law, &how);
    Ended::broken_by(d, Found { case: runs.case(others, broke.at), how, from })
}

fn in_few_words(ctx: &Ctx<'_>, law: &Law<'_>, how: &str) -> Diag {
    let info = &law.decl.info;
    Diag::new(Severity::Failure, "F-LAW", format!("law {} is false on {how}", info.name))
        .with_span(law.decl.body.span)
        .in_decl(&ctx.prog.qualified(info))
}

/// How it ends on a run that is as small as it gets, and that `broke` says breaks it.
fn shown(ctx: &Ctx<'_>, law: &Law<'_>, case: Breaking, broke: &Break) -> Ended {
    let Breaking { runs, others, how, from, .. } = case;
    let mut d = render::counterexample(ctx, law, &runs, &others, broke, from);
    if let Start::Drawn(w) = &runs.first().start {
        d = crate::missing::offer(ctx, law.id, w, d);
    }
    let d = d.in_decl(&ctx.prog.qualified(&law.decl.info)).with_note(how.clone());
    Ended::broken_by(d, Found { case: runs.case(others, broke.at), how, from })
}

/// Whether what breaks the law is only that it does not hold of a drawn world, where it is assumed: no trace starts
/// there. An error is never that: it is the law's own.
fn never_allowed(law: &Law<'_>, runs: &Runs, found: &Break) -> bool {
    runs.first().start.drawn().is_some()
        && law.assumed_at_the_start()
        && found.at == 0
        && matches!(found.how, How::False)
}

/// Why a trace did not hold. Values stay on their thread; a trace that breaks the law is run again from its number on
/// the calling thread.
pub(crate) enum Failure {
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

/// One generated trace, or a pair of them, and the sets of the law's other parameters it is judged with.
struct OneTrace {
    /// The laws that were false of the worlds drawn for its start, when none was left.
    refused_by: BTreeSet<LawId>,
    begun: Begun,
    runs: Runs,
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
        for run in self.runs.all() {
            for (event, reply) in &run.steps {
                record.line(&format!("{} -> {}", exact(prog, &Value::Event(event.clone())), exact(prog, reply)));
            }
            for (state, v) in prog.states.iter().zip(run.worlds.last().iter().flat_map(|w| &w.states)) {
                record.value(&prog.qualified(&state.info), &exact(prog, v));
            }
        }
        for (name, v) in self.sets.iter().flatten() {
            record.value(name, &exact(prog, v));
        }
        record
    }

    /// The law with every set of parameters. The start was drawn before them: where one refutes it, that world was never
    /// allowed, and nothing that came of it counts.
    fn judge(&self, ctx: &Ctx<'_>, law: &Law<'_>) -> Judged {
        let places: Places = self.runs.places();
        let mut worst: Option<(usize, Break)> = None;
        for (set, others) in self.sets.iter().enumerate() {
            let Some(found) = judge(ctx, law, &places, others) else { continue };
            if never_allowed(law, &self.runs, &found) {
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
        let places = self.runs.places();
        law.moves.ahead.is_some() && self.sets.iter().any(|others| is_open(ctx, law, &places, others))
    }

    /// What there is to count of it, `came` being what judging it came to.
    fn tally(&self, prog: &Program, law: &Law<'_>, came: &Came) -> Traces {
        let named = law.decl.trace().map(|(_, set)| &set.rules[..]).unwrap_or_default();
        let calls = named.iter().map(|r| self.calls_of(*r, prog.rule(*r))).collect();
        if self.point.is_some() {
            return Traces { calls, faults: 1, ..Traces::default() };
        }
        let is_met = |q: &Place| came.choices.get(q).is_some_and(|ways| ways.yes);
        let pairs = law
            .decl
            .is_of_pairs()
            .then(|| Pairs { met: (!law.premises.is_empty()).then(|| u32::from(law.premises.iter().any(is_met))) });
        Traces { calls, pairs, ..law.judged(prog, &self.runs) }
    }

    /// What came of the steps of one rule.
    fn calls_of(&self, r: RuleId, rule: &RuleDecl) -> Calls {
        let clauses: Vec<&str> = rule.clauses().map(|(_, g)| g.error.error.name.as_str()).collect();
        let mut calls = Calls { accepted: 0, refused: vec![0; clauses.len() + 1] };
        for (_, reply) in self.runs.all().flat_map(|run| &run.steps).filter(|(e, _)| e.rule() == Some(r)) {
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

/// The run that stops of trace number `i`, and which trace that is.
fn stopping(ctx: &Ctx<'_>, law: &Law<'_>, points: &[Point], i: u32) -> Option<(TraceRun, String)> {
    match trace_of(ctx, law, points, i) {
        Ok(t) => {
            let at = t.at();
            if let Runs::One(run) = t.runs { Some((run, at)) } else { None }
        }
        // A world that is drawn is where its trace starts: no call leads there.
        Err(_) if law.decl.given.is_empty() && (i.is_multiple_of(2) || ctx.cfg.reached_only) => {
            let decl = ctx.prog.qualified(&law.decl.info);
            let seed = seed_for(ctx.cfg.seed, &decl, u64::from(i));
            let world = seed_for(ctx.cfg.seed, &format!("{decl}#world"), u64::from(i));
            Some((stops_on_the_way(ctx, &mut Rng::new(seed), &law.moves, world)?, format!("trace {i}, seed {seed}")))
        }
        Err(_) => None,
    }
}

/// Why trace number `i` stops, on the smallest run that does: a program that is wrong by itself is so without the law.
/// Where finding that takes long, `says` hears of the first before.
fn stops_sooner(ctx: &Ctx<'_>, law: &Law<'_>, points: &[Point], i: u32, says: Says<'_>) -> Option<Diag> {
    let (found, made) = ctx.watched.by.metered(|| stopping(ctx, law, points, i));
    let (run, at) = found?;
    run.halted.as_ref()?;
    let d = run.stopped.clone()?;
    if made.steps >= SLOW {
        let diag = d.clone().in_decl(&ctx.prog.qualified(&law.decl.info));
        says(Broke { on: at.clone(), calls: Some(run.prefix.len() + run.steps.len()), diag });
    }
    let (run, d) = shrink_stopped(ctx, law, run, d);
    let halted = run.halted.as_ref()?;
    let before = run.before.choices().len() + run.after.choices().len();
    let way = if d.limit.is_some() && before > 0 {
        format!(
            "{before} calls and other choices came before it; nobody looked for a shorter run that comes to the limit"
        )
    } else {
        render::way_to_the_stop(ctx, &run, halted)
    };
    let d = d.with_note(way);
    let d = match &run.start {
        Start::Drawn(w) => crate::missing::offer(ctx, law.id, w, d),
        _ => d,
    };
    let from_a_call = d.code == "E-CLAIM" && matches!(halted.next, Next::Call(_));
    let d = if from_a_call { d.with_note(ANY_VALUE) } else { d };
    Some(d.with_note(at))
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
    // Not from the seed of the scene, which drew the arguments of the call: these would be the same again.
    let mut rng = Rng::new(seed_for(ctx.cfg.seed, &format!("{decl}#asked"), u64::from(index)));
    let drawn = (0..sets(law.decl)).map(|_| other_params(ctx, law.decl, &run, &mut rng));
    let mut sets = drawn.collect::<Result<Vec<_>, _>>().map_err(|d| d.in_decl(&decl))?;
    if let (Some(first), Some(call)) = (sets.first_mut(), run.after.choices().iter().find_map(Choice::call)) {
        *first = with_arguments(ctx, law.decl, std::mem::take(first), call);
    }
    let runs = Runs::One(run);
    Ok(OneTrace { refused_by: BTreeSet::new(), begun: Begun::default(), runs, sets, index, seed, point: Some(point) })
}

/// Trace number `i` of a law, and the one beside it where the law compares two: a pure function of the base seed, the
/// law's name and `i`. With a `@given` it starts there, and draws nothing for it. Else odd traces start from a random
/// lawful world, unless [`Config::reached_only`], even ones from a reached one.
fn one_trace(ctx: &Ctx<'_>, law: &Law<'_>, i: u32) -> Result<OneTrace, Diag> {
    let decl = ctx.prog.qualified(&law.decl.info);
    let seed = seed_for(ctx.cfg.seed, &decl, u64::from(i));
    let mut rng = Rng::new(seed);
    let mut start = if law.decl.given.is_empty() { Start::Reached } else { Start::Given };
    let (mut broke_with, mut refused_by) = (None, BTreeSet::new());
    let (drawn, begun) = first_world(ctx, law, i, &mut rng)?;
    if let Some(drawn) = drawn {
        match drawn {
            Ok(drawn) => (start, broke_with) = (Start::Drawn(drawn.world), drawn.broke_with),
            Err(laws) => refused_by = laws,
        }
    }
    let world = seed_for(ctx.cfg.seed, &format!("{decl}#world"), u64::from(i));
    let run = generate(ctx, &mut rng, &law.moves, start, world, is_close(i))
        .map_err(|d| d.in_decl(&decl).with_note(format!("trace {i}, seed {seed}")))?;
    let runs = if law.decl.is_of_pairs() {
        Runs::Two(Box::new(Pair::draw(ctx, &law.moves, run, &mut rng).map_err(|d| d.in_decl(&decl))?))
    } else {
        Runs::One(run)
    };
    let sets = match broke_with {
        Some(others) => vec![others],
        None => (0..sets(law.decl))
            .map(|_| other_params(ctx, law.decl, runs.first(), &mut rng))
            .collect::<Result<_, _>>()
            .map_err(|d| d.in_decl(&decl))?,
    };
    Ok(OneTrace { refused_by, begun, runs, sets, index: i, seed, point: None })
}

/// The drawn world that trace number `i` starts from, or the laws that left none. `None`: it starts from a reached one, or
/// from that of the law's `@given`. With it what it took from those laws.
fn first_world(ctx: &Ctx<'_>, law: &Law<'_>, i: u32, rng: &mut Rng) -> Result<(Option<Begins>, Begun), Diag> {
    if !law.decl.given.is_empty() || i.is_multiple_of(2) || ctx.cfg.reached_only {
        return Ok((None, Begun::default()));
    }
    let (drawn, took) = ctx.watched.by.metered(|| lawful_world(ctx, &law.starts_under, Some(law.id), rng));
    let drawn = drawn.map_err(|d| d.in_decl(&ctx.prog.qualified(&law.decl.info)))?;
    let begun = Begun { says: vec![began(ctx, &drawn)], took, ..Begun::default() };
    Ok((Some(drawn), begun))
}

/// What the traces of a law take from the laws that narrow its starts ([`Traces::begun`]), without a step of any.
/// `more` are the numbers of those it went on with. `None` where the law says so itself, or a start cannot be drawn.
pub(crate) fn begun(ctx: &mut Ctx<'_>, l: LawId, more: Range<u32>) -> Option<Begun> {
    let (program, prog, cfg) = (ctx.program, ctx.prog, ctx.cfg);
    let law = Law::new(prog, l).filter(|law| law.decl.given.is_empty())?;
    let name = prog.qualified(&law.decl.info);
    let all = cfg.traces.saturating_add(u32::try_from(more.len()).unwrap_or(u32::MAX));
    let one = |ctx: &mut Ctx<'_>, i: u32| {
        let i = i.checked_sub(cfg.traces).map_or(i, |on| more.start.saturating_add(on));
        let mut rng = Rng::new(seed_for(cfg.seed, &name, u64::from(i)));
        let (begun, failure) = match first_world(ctx, &law, i, &mut rng) {
            Ok((_, begun)) => (begun, None),
            Err(d) => (Begun::default(), Some(Failure::Stopped(d))),
        };
        RunResult { tally: Traces { begun, ..Traces::default() }, failure, record: None }
    };
    let together = Together::default();
    let start = || Ctx::watching(program, cfg, &together).studied(&law.mentions);
    let merged = decide(all, cfg.jobs, Failure::weight, start, one);
    merged.first.is_none().then_some(Begun { more, ..merged.tally.begun })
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
    use crate::Status;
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
            judge(&ctx, &law, &t.runs.places(), &t.sets[0]).map(|b| match b.how {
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

    /// A run that broke the law is made again to be shown. One that holds then is never a pass.
    #[test]
    fn a_law_that_holds_when_it_is_asked_again_is_a_fault_of_the_toolchain() {
        let p = program("law l(t: Trace[up]) = t.states.all(it.n < 1_000_000);");
        let law = Law::new(&p.prog, LawId(0)).unwrap();
        let ctx = Ctx::new(&p, Config::default());
        let is_not_heard = &mut |broke: Broke| panic!("{broke:?}");
        for is_shown in [true, false] {
            let mut t = one_trace(&ctx, &law, 0).unwrap();
            let (others, how) = (t.sets.swap_remove(0), "trace 0 of 200".into());
            let case = Breaking { runs: t.runs, others, how, from: 40, steps: SLOW };
            let ended = if is_shown { broken(&ctx, &law, case, is_not_heard) } else { as_drawn(&ctx, &law, case) };
            let d = ended.diag.unwrap();
            assert_eq!((ended.status, d.code), (Status::Fail, "E-RUNTIME"));
            assert!(
                d.message.contains("trace 0 of 200") && d.message.contains("a bug of the interpreter"),
                "{}",
                d.message
            );
        }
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
