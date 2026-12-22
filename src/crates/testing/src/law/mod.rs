//! Laws over random traces, with a shrunk counterexample written as a test.

mod render;
mod shrink;
mod start;
mod verdict;

use crate::counterexample::{BrokenTrace, Counterexample, Ended};
use crate::found::Found;
use crate::scenario::Ctx;
use crate::trace::{TraceRun, generate, prefix_rules};
use render::{broke_at, counterexample};
use shrink::shrink;
use spec_lang_diag::Diag;
use spec_lang_engine::display::show;
use spec_lang_engine::{Event, Value};
use spec_lang_ir::*;
use spec_lang_world::parallel::{RunResult, decide};
use spec_lang_world::{Record, Rng, Weight, seed_for};
use start::{lawful_world, other_params};
use std::rc::Rc;
use verdict::{Verdict, holds_at_start, verdict};

/// Check a law; `lawful` counts the traces that were judged from a lawful random world.
pub(crate) fn run_law(ctx: &mut Ctx<'_>, l: LawId, lawful: &mut u32) -> Ended {
    let (program, prog) = (ctx.program, ctx.prog);
    let law = prog.law(l);
    let decl = prog.qualified(&law.info);
    let Some((ti, TraceSet { rules: traced, .. })) = law.trace() else {
        let d = Diag::error("E-TYPE-MISMATCH", law.info.span, "a law needs a Trace parameter").with_decl(decl);
        return Ended::stopped(d);
    };
    let prefix = prefix_rules(prog, traced);
    let cfg = ctx.cfg;
    let one = |ctx: &mut Ctx<'_>, i| {
        let t = match one_trace(ctx, law, &decl, ti, traced, &prefix, i) {
            Ok(t) => t,
            Err(d) => return RunResult { tally: 0, failure: Some(LawFailure::Broken(d)), record: None },
        };
        let record = ctx.cfg.digests.then(|| t.record(ctx));
        let broken = |d: Diag| Some(LawFailure::Broken(d.in_decl(&decl).with_note(t.at())));
        let failure = match verdict(ctx, law, &t.run, t.run.steps.len(), &t.others) {
            // Of a trace that stopped nothing more is known.
            Verdict::Holds => t.run.stopped.clone().and_then(broken),
            Verdict::Broken(d) => broken(d),
            // The start was drawn before the law's other parameters. Where they refute it, no rule was judged.
            Verdict::False if t.run.start.is_some() && !holds_at_start(ctx, law, &t.run, &t.others) => {
                return RunResult { tally: 0, failure: t.run.stopped.clone().and_then(broken), record };
            }
            Verdict::False => Some(LawFailure::False),
        };
        RunResult { tally: u32::from(t.run.start.is_some()), failure, record }
    };
    let merged = decide(cfg.traces, cfg.jobs, LawFailure::weight, || Ctx::new(program, cfg), one);
    *lawful = merged.tally;
    match merged.first {
        None => Ended::pass(merged.digest),
        Some((_, LawFailure::Broken(d))) => Ended::stopped(d),
        Some((i, LawFailure::False)) => {
            // Run that trace again here, where its values can live, and shrink it.
            let t = match one_trace(ctx, law, &decl, ti, traced, &prefix, i) {
                Ok(t) => t,
                Err(d) => return Ended::stopped(d),
            };
            let total = t.run.prefix.len() + t.run.steps.len();
            let run = shrink(ctx, law, t.run, &t.others);
            let broke_at = broke_at(ctx, law, &run, &t.others);
            let mut d = counterexample(ctx, law, &run, &t.others, broke_at, total);
            if let Some(w) = &run.start {
                d = crate::missing::offer(ctx, law, w, d);
            }
            let how = format!("trace {i} of {}, seed {} (base seed {})", cfg.traces, t.seed, cfg.seed);
            let d = d.in_decl(&decl).with_note(&how);
            let calls = |xs: Vec<(Rc<Event>, Value)>| xs.into_iter().map(|(e, _)| e).collect();
            let trace = BrokenTrace {
                start: run.start,
                prefix: calls(run.prefix),
                steps: calls(run.steps),
                others: t.others,
                broke_at,
            };
            Ended::broken_by(d, Found { case: Counterexample::Trace(trace), how, from: total })
        }
    }
}

/// Why a trace did not hold. Values stay on their thread; a false law is
/// replayed from its number on the calling thread.
enum LawFailure {
    Broken(Diag),
    False,
}

impl LawFailure {
    fn weight(&self) -> Weight {
        match self {
            LawFailure::Broken(d) => Weight::of(d.code),
            LawFailure::False => Weight::Failed,
        }
    }
}

/// One generated trace and the law's other parameters.
struct OneTrace {
    run: TraceRun,
    others: Vec<(String, Value)>,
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

/// Trace number `i` of a law: a pure function of the base seed, the law's
/// name and `i`. Odd traces start from a random lawful world, even ones
/// from a reached one.
fn one_trace(
    ctx: &Ctx<'_>,
    law: &LawDecl,
    decl: &str,
    ti: usize,
    traced: &[RuleId],
    prefix: &[RuleId],
    i: u32,
) -> Result<OneTrace, Diag> {
    let seed = seed_for(ctx.cfg.seed, decl, u64::from(i));
    let mut rng = Rng::new(seed);
    let start = if i % 2 == 1 { lawful_world(ctx, &mut rng).map_err(|d| d.in_decl(decl))? } else { None };
    let run = generate(ctx, &mut rng, traced, prefix, start)
        .map_err(|d| d.in_decl(decl).with_note(format!("trace {i}, seed {seed}")))?;
    let others = other_params(ctx, law, ti, &run, &mut rng).map_err(|d| d.in_decl(decl))?;
    Ok(OneTrace { run, others, index: i, seed })
}
