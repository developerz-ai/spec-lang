//! The run that broke a law, step by step, for whoever tells it.

use super::Law;
use crate::counterexample::Counterexample;
use crate::scenario::Ctx;
use crate::trace::{Beside, Choice, Pair, Part, TraceRun, replay};
use spec_lang_diag::{Diag, Severity};
use spec_lang_engine::{Event, Value, World};
use spec_lang_ir::LawId;
use spec_lang_types::Checked;
use spec_lang_world::Config;
use std::rc::Rc;

/// A trace that was run again.
#[derive(Clone, Debug)]
pub struct Retold {
    /// What led from the initial world to its start.
    pub before: Vec<RetoldStep>,
    pub steps: Vec<RetoldStep>,
    /// The start world, then the world after each step.
    pub worlds: Vec<World>,
    /// The world every trace that draws none begins with.
    pub initial: World,
}

#[derive(Clone, Debug)]
pub struct RetoldStep {
    pub event: Rc<Event>,
    pub reply: Value,
    /// Nobody called it: an event did, its delivery came once more, or it fell due.
    pub caused: bool,
    /// The time that passed before it, in nanoseconds.
    pub passed: i128,
}

/// The runs of `case` on the program it was found in, where they break `law`: one, or two that begin alike. What led to
/// their start is told of the first.
pub fn retold(program: &Checked, cfg: Config, law: LawId, case: &Counterexample) -> Result<Vec<Retold>, Diag> {
    let mut ctx = Ctx::new(program, cfg);
    ctx.stand_at(law);
    let initial = ctx.interp()?.world;
    let moves = Law::new(&program.prog, law).map(|l| l.moves).ok_or_else(|| {
        let what = format!("`{}` is of no trace", program.prog.law(law).info.name);
        Diag::new(Severity::Error, "E-RUNTIME", what)
    })?;
    let runs = match case {
        Counterexample::Args(_) => Vec::new(),
        Counterexample::Trace(t) => vec![replay(&ctx, &moves, &t.start, t.seed, t.faults, &t.prefix, &t.steps)?],
        Counterexample::Pair(t) => {
            let Pair { first, second, .. } = Pair::replay(&ctx, &moves, &t.start, t.seed, &t.prefix, &t.turns)?;
            vec![first, second]
        }
    };
    Ok(runs.into_iter().map(|run| told(run, &initial)).collect())
}

fn told(run: TraceRun, initial: &World) -> Retold {
    let part = |part: &Part, all: &[(Rc<Event>, Value)]| {
        let of = |(choice, made, beside): (&Choice, std::ops::Range<usize>, &Beside)| {
            let (caused, first, by) = (choice.call().is_none(), made.start, beside.by);
            let steps = made.clone().zip(all.get(made).unwrap_or_default());
            steps.map(move |(i, (event, reply))| RetoldStep {
                event: event.clone(),
                reply: reply.clone(),
                caused,
                passed: if i == first { by } else { 0 },
            })
        };
        part.turns().flat_map(of).collect::<Vec<_>>()
    };
    let (before, mut steps) = (part(&run.before, &run.prefix), part(&run.after, &run.steps));
    // Of several things that fell due on one way each has its own time.
    for (step, around) in steps.iter_mut().zip(run.worlds.windows(2)) {
        step.passed = around[1].now - around[0].now;
    }
    Retold { before, steps, worlds: run.worlds, initial: initial.clone() }
}
