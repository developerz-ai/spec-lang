//! The faults of tasks that nobody has to list (`docs/idea/06-logic-and-tests.md`, Testing a task). For a law whose trace
//! has a task that calls out, beside the drawn traces: one call that leads to such a run, followed to its end, and the
//! same again with one thing going wrong, once for each thing at each call. Chance rarely loses five replies in a row,
//! and a clause that nobody wrote for the fifth is found only there.

use crate::law::Law;
use crate::owned;
use crate::scenario::Ctx;
use crate::trace::{Next, Start, TraceRun, random_event, traced};
use spec_lang_diag::Diag;
use spec_lang_engine::Event;
use spec_lang_engine::Interp;
use spec_lang_engine::machine::faults::{Fate, Planned};
use spec_lang_ir::*;
use spec_lang_world::{Rng, seed_for};
use std::rc::Rc;

/// The calls that are tried, each from a start of its own; the first starts from the initial world, all of them from the
/// `@given` of a law that has one.
const SCENES: u32 = 4;
/// The calls to the outside of one scene that are made to go wrong.
const CALLS: usize = 8;
/// How much may happen after the call, before nobody looks any longer.
const FOLLOWED: u32 = 200;

/// One trace whose faults are planned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Point {
    /// Which call, from which start.
    scene: u32,
    plan: Planned,
    /// What started the run comes twice: the call of a task again, or the delivery that led to it.
    twice: bool,
}

impl Point {
    /// What goes wrong, for whoever reads the counterexample.
    pub(crate) fn text(&self) -> String {
        let Planned { from, on, fate } = self.plan;
        let n = from + 1;
        match (self.twice, fate) {
            (true, _) => "what starts the run comes twice".into(),
            (_, Fate::ReplyLost) if on => format!("the replies are lost, from call {n} to the outside on"),
            (_, Fate::ReplyLost) => format!("the reply to call {n} to the outside is lost"),
            (_, Fate::RequestLost) => format!("call {n} to the outside is lost on its way there"),
            (_, Fate::CutOff) => format!("the process stops in call {n} to the outside"),
            (_, Fate::Answered | Fate::Twice) => "nothing goes wrong".into(),
        }
    }
}

/// The traces of `law` whose faults are planned: none where no task of it calls out.
pub(crate) fn points(ctx: &Ctx<'_>, law: &Law<'_>) -> Vec<Point> {
    let mut out = Vec::new();
    // Where two runs are compared, what goes wrong is drawn, for both.
    if law.decl.is_of_pairs() || !leads_out(ctx.prog, law) {
        return out;
    }
    for scene in 0..SCENES {
        let point = |plan, twice| Point { scene, plan, twice };
        // A scene that stops on the way has no calls that could go wrong; the drawn traces show why it stops.
        let Ok((_, made)) = follow(ctx, law, point(Planned::NOTHING, false)) else { continue };
        for (from, may_be_lost) in made.iter().copied().enumerate().take(CALLS) {
            let mut wrong = |on, fate| out.push(point(Planned { from, on, fate }, false));
            if may_be_lost {
                wrong(false, Fate::ReplyLost);
                wrong(false, Fate::RequestLost);
                wrong(true, Fate::ReplyLost);
            }
            if law.moves.crash {
                wrong(false, Fate::CutOff);
            }
        }
        if !made.is_empty() {
            out.push(point(Planned::NOTHING, true));
        }
    }
    out
}

/// The trace of a point.
pub(crate) fn run(ctx: &Ctx<'_>, law: &Law<'_>, point: Point) -> Result<TraceRun, Diag> {
    follow(ctx, law, point).map(|(run, _)| run)
}

/// The number that a scene draws from.
pub(crate) fn seed(ctx: &Ctx<'_>, law: &Law<'_>, point: Point) -> u64 {
    seed_for(ctx.cfg.seed, &format!("{}#fault", ctx.prog.qualified(&law.decl.info)), u64::from(point.scene))
}

/// Whether a task that the law traces, or that its rules cause, waits for a reply from outside.
fn leads_out(p: &Program, law: &Law<'_>) -> bool {
    law.decl.trace().is_some_and(|(_, set)| calls_out(p, set))
}

fn calls_out(p: &Program, set: &TraceSet) -> bool {
    p.caused_by(set).into_iter().any(|r| p.rule(r).kind == RuleKind::Task && p.calls_out(r))
}

/// The call of a scene and all that comes of it, and of each call to the outside whether it can be lost.
fn follow(ctx: &Ctx<'_>, law: &Law<'_>, point: Point) -> Result<(TraceRun, Vec<bool>), Diag> {
    let (p, moves, seed) = (ctx.prog, &law.moves, seed(ctx, law, point));
    let mut rng = Rng::new(seed);
    let start = if law.decl.given.is_empty() { Start::Reached } else { Start::Given };
    let mut it = traced(ctx, moves, &start, seed)?;
    let mut run = TraceRun { start, seed, faults: Some(point.plan), ..TraceRun::default() };
    if point.scene == 0 {
        run.starts(&mut it, moves);
    } else {
        run.is_led_to(ctx, &mut it, &mut rng, moves)?;
    }
    let leads = |r: &RuleId| calls_out(p, &TraceSet { rules: vec![*r], ..TraceSet::default() });
    let calls: Vec<RuleId> = moves.calls.iter().copied().filter(leads).collect();
    let calls = owned::callable(p, &calls, &it.world);
    // Where only time starts the run nobody calls.
    let call = if calls.is_empty() { None } else { Some(random_event(ctx, &mut it, &mut rng, &calls)?) };
    let mut goes_on = run.goes(ctx, &mut it, call.clone().map_or(Next::Due(0), Next::Call), &mut rng);
    if goes_on {
        goes_on = settles(ctx, &mut run, &mut it, &mut rng);
    }
    if goes_on && point.twice {
        let again = match &call {
            Some(e) if is_task(p, e) => Some(Next::Call(e.clone())),
            _ => it.repeatable().checked_sub(1).and_then(|last| u32::try_from(last).ok()).map(Next::Again),
        };
        if again.is_some_and(|again| run.goes(ctx, &mut it, again, &mut rng)) {
            settles(ctx, &mut run, &mut it, &mut rng);
        }
    }
    let made = std::mem::take(&mut it.machine.outside);
    run.look_ahead(ctx, &mut it, moves);
    Ok((run, made))
}

fn is_task(p: &Program, e: &Rc<Event>) -> bool {
    e.rule().is_some_and(|r| p.rule(r).kind == RuleKind::Task)
}

/// What waits runs and what sleeps goes on at its time, until no run is left. `false`: it stopped.
fn settles(ctx: &Ctx<'_>, run: &mut TraceRun, it: &mut Interp<'_>, rng: &mut Rng) -> bool {
    for _ in 0..FOLLOWED {
        let next = if it.waiting() > 0 {
            Next::Ready(0)
        } else if it.only_rings(|_, _| true) {
            return true;
        } else {
            Next::Due(0)
        };
        if !run.goes(ctx, it, next, rng) {
            return false;
        }
    }
    true
}
