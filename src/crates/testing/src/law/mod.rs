//! Laws over random traces, with a shrunk counterexample written as a test.

mod again;
mod render;
mod shrink;
mod start;
mod verdict;

use crate::counterexample::{BrokenTrace, Counterexample, Ended};
use crate::found::Found;
use crate::report::Traces;
use crate::scenario::Ctx;
use crate::trace::{TraceRun, generate, prefix_rules};
pub(crate) use again::again;
use shrink::shrink;
use spec_lang_diag::{Diag, Severity};
use spec_lang_engine::display::show;
use spec_lang_engine::{Event, Value};
use spec_lang_ir::laws::{narrowing, whole_decides};
use spec_lang_ir::*;
use spec_lang_world::parallel::{RunResult, decide};
use spec_lang_world::{Record, Rng, Weight, seed_for};
use start::{lawful_world, other_params};
use std::collections::BTreeSet;
use std::rc::Rc;
use verdict::{Break, How, judge};

/// A law, and what its form says of how to judge it.
pub(crate) struct Law<'p> {
    pub(crate) id: LawId,
    pub(crate) decl: &'p LawDecl,
    traced: &'p [RuleId],
    /// The rules whose calls may lead to a start world.
    prefix: Vec<RuleId>,
    /// A trace on which it holds is one on every prefix of which it holds.
    whole_decides: bool,
    /// The laws whose `false` on a drawn world keeps a trace from starting there; itself among them when what it says
    /// of single states is assumed before each step.
    starts_under: Vec<LawId>,
}

impl<'p> Law<'p> {
    /// `None` for a law without a trace, which no program has.
    fn new(prog: &'p Program, id: LawId) -> Option<Self> {
        let decl = prog.law(id);
        let (_, TraceSet { rules: traced, .. }) = decl.trace()?;
        let (prefix, whole_decides) = (prefix_rules(prog, traced), whole_decides(prog, id));
        Some(Law { id, decl, traced, prefix, whole_decides, starts_under: narrowing(prog, id) })
    }

    /// Whether no trace starts where the law itself is false.
    fn assumed_at_the_start(&self) -> bool {
        self.starts_under.contains(&self.id)
    }
}

/// The law's other parameters, by name.
type Others = Vec<(String, Value)>;

/// Check a law; `counted` says what was judged.
pub(crate) fn run_law(ctx: &mut Ctx<'_>, l: LawId, counted: &mut Traces) -> Ended {
    let (program, prog, cfg) = (ctx.program, ctx.prog, ctx.cfg);
    let Some(law) = Law::new(prog, l) else {
        let info = &prog.law(l).info;
        let d = Diag::error("E-TYPE-MISMATCH", info.span, "a law needs a Trace parameter");
        return Ended::stopped(d.with_decl(prog.qualified(info)));
    };
    let one = |ctx: &mut Ctx<'_>, i| {
        let t = match one_trace(ctx, &law, i) {
            Ok(t) => t,
            Err(d) => return RunResult { tally: Traces::default(), failure: Some(Failure::Stopped(d)), record: None },
        };
        let record = ctx.cfg.digests.then(|| t.record(ctx));
        let found = judge(ctx, &law, &t.run, &t.others);
        // The start was drawn before the law's other parameters. Where they refute it, no rule was judged.
        let dropped = found.as_ref().is_some_and(|b| never_allowed(&law, &t.run, b));
        // Of a trace that stopped nothing more is known.
        let failure = found
            .filter(|_| !dropped)
            .map(|b| Failure::Law(b.how.weight()))
            .or_else(|| t.run.stopped.as_ref().map(|d| Failure::Stopped(d.clone().with_note(t.at()))));
        let refused_by = if dropped { BTreeSet::from([law.id]) } else { t.refused_by };
        let refused_by = refused_by.into_iter().map(|l| ctx.prog.qualified(&ctx.prog.law(l).info)).collect();
        let judged = if dropped { Traces::default() } else { Traces::one(t.run.steps.len(), t.run.start.is_some()) };
        let tally = Traces { refused_by, ..judged };
        RunResult { tally, failure, record }
    };
    let together = ctx.watched.together();
    let merged = decide(cfg.traces, cfg.jobs, Failure::weight, || Ctx::watching(program, cfg, &together), one);
    *counted = merged.tally;
    match merged.first {
        None => Ended::pass(merged.digest),
        Some((_, Failure::Stopped(d))) => Ended::stopped(d.in_decl(&prog.qualified(&law.decl.info))),
        Some((i, Failure::Law(_))) if cfg.verdict_only => {
            let d = Diag::new(Severity::Failure, "F-LAW", format!("law {} is false on trace {i}", law.decl.info.name));
            Ended::stopped(d.with_span(law.decl.body.span).in_decl(&prog.qualified(&law.decl.info)))
        }
        // Run that trace again here, where its values can live, and shrink it.
        Some((i, Failure::Law(_))) => match one_trace(ctx, &law, i) {
            Ok(t) => {
                let how = format!("trace {i} of {}, seed {} (base seed {})", cfg.traces, t.seed, cfg.seed);
                let from = t.run.prefix.len() + t.run.steps.len();
                broken(ctx, &law, t.run, t.others, how, from)
            }
            Err(d) => Ended::stopped(d),
        },
    }
}

/// How the check of a law ends on a run that breaks it: with that run, shrunk. `how` says which run it is, `from` how
/// many calls it had when it was found.
pub(crate) fn broken(ctx: &Ctx<'_>, law: &Law<'_>, run: TraceRun, others: Others, how: String, from: usize) -> Ended {
    let Some(first) = judge(ctx, law, &run, &others) else { return Ended::pass(None) };
    let (run, broke) = shrink(ctx, law, run, &others, first);
    shown(ctx, law, run, others, &broke, how, from)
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
    let calls = |xs: Vec<(Rc<Event>, Value)>| xs.into_iter().map(|(e, _)| e).collect();
    let trace = BrokenTrace {
        start: run.start,
        prefix: calls(run.prefix),
        steps: calls(run.steps),
        others,
        broke_at: broke.at,
    };
    Ended::broken_by(d, Found { case: Counterexample::Trace(trace), how, from })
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
    Law(Weight),
}

impl Failure {
    fn weight(&self) -> Weight {
        match self {
            Failure::Stopped(d) => Weight::of(d.code),
            Failure::Law(weight) => *weight,
        }
    }
}

/// One generated trace and the law's other parameters.
struct OneTrace {
    /// The laws that were false of the worlds drawn for its start, when none was left.
    refused_by: BTreeSet<LawId>,
    run: TraceRun,
    others: Others,
    index: u32,
    seed: u64,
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
        for (name, v) in &self.others {
            record.value(name, &show(prog, v));
        }
        record
    }

    fn at(&self) -> String {
        format!("trace {}, seed {}", self.index, self.seed)
    }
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
    let run = generate(ctx, &mut rng, law.traced, &law.prefix, start)
        .map_err(|d| d.in_decl(&decl).with_note(format!("trace {i}, seed {seed}")))?;
    let others = match broke_with {
        Some(others) => others,
        None => other_params(ctx, law.decl, &run, &mut rng).map_err(|d| d.in_decl(&decl))?,
    };
    Ok(OneTrace { refused_by, run, others, index: i, seed })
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
            judge(&ctx, &law, &t.run, &t.others).map(|b| match b.how {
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
