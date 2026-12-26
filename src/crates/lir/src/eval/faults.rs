//! The faults of tasks that nobody has to list (`README.md`, Planned faults): for a law whose trace has a task that calls
//! out, one call that leads to such a run, followed to its end, and the same again with one thing going wrong.

use super::kernel::Traced;
use super::machine::{Halted, Machine};
use super::owned;
use super::run::{Ctx, halt_diag};
use super::task::{Answer, Outside, Planned};
use super::trace::{TraceRun, begun, drawing, lead, random_event, registers};
use super::value::Event;
use crate::program::Law;
use spec_lang_diag::Diag;
use spec_lang_ir::{RuleId, RuleKind};
use spec_lang_world::{Rng, seed_for};

/// The calls that are tried, each from a start of its own; the first starts from the initial world, all of them from the
/// `@given` of a law that has one.
const SCENES: u32 = 4;
/// The calls to the outside of one scene that are made to go wrong.
const CALLS: usize = 8;
/// How much may happen after the call.
const FOLLOWED: u32 = 200;

/// One trace whose faults are planned.
#[derive(Clone, Copy, Debug)]
pub(super) struct Point {
    scene: u32,
    plan: Planned,
    /// What started the run comes twice.
    twice: bool,
}

/// What came of a point: the trace, the call it began with, and of each call to the outside whether it can be lost.
pub(super) struct Followed<'l> {
    pub(super) run: TraceRun<'l>,
    pub(super) call: Option<Event<'l>>,
    made: Vec<bool>,
}

/// The traces of `law` whose faults are planned: none where no task of it calls out.
pub(super) fn points(ctx: &Ctx<'_>, law: &Law) -> Vec<Point> {
    let mut out = Vec::new();
    for scene in if law.calls_out.is_empty() { 0..0 } else { 0..SCENES } {
        let point = |plan, twice| Point { scene, plan, twice };
        // A scene that stops on the way has no calls that could go wrong; the drawn traces show why it stops.
        let Ok(Followed { made, .. }) = follow(ctx, law, point(Planned::NOTHING, false)) else { continue };
        for (from, may_be_lost) in made.iter().copied().enumerate().take(CALLS) {
            let mut wrong = |on, how| out.push(point(Planned { from, on, how }, false));
            if may_be_lost {
                wrong(false, Answer::LosesReply);
                wrong(false, Answer::LosesRequest);
                wrong(true, Answer::LosesReply);
            }
            if law.crash {
                wrong(false, Answer::Crashes);
            }
        }
        if !made.is_empty() {
            out.push(point(Planned::NOTHING, true));
        }
    }
    out
}

/// The number that a scene draws from.
fn seed(ctx: &Ctx<'_>, law: &Law, point: Point) -> u64 {
    seed_for(ctx.cfg.seed, &format!("{}#fault", law.info.qualified), u64::from(point.scene))
}

/// The call of a scene and all that comes of it.
pub(super) fn follow<'l>(ctx: &Ctx<'l>, law: &'l Law, point: Point) -> Result<Followed<'l>, Diag> {
    let seed = seed(ctx, law, point);
    let mut rng = Rng::new(seed);
    let mut m = begun(ctx, law, seed)?;
    if point.scene > 0 && law.given.is_empty() {
        lead(ctx, &mut m, &mut rng, law)?;
    }
    let outside = Outside::Planned { plan: point.plan, made: Vec::new() };
    m.around.traced = Some(Traced { fires: law.fires.clone(), outside: Some(outside), ..Traced::default() });
    m.keeps_steps(ctx.cfg.kept);
    let mut run = TraceRun::from(m.seen(), m.now());
    let calls: Vec<RuleId> = law.traced.iter().copied().filter(|r| law.calls_out.contains(r)).collect();
    let calls = owned::callable(ctx.lir, &calls, &m.world);
    // Where only time starts the run nobody calls.
    let call =
        if calls.is_empty() { None } else { Some(random_event(ctx, &mut m, &mut rng, &calls, &law.mentions, None)?) };
    if call.is_some() {
        registers(ctx, &mut m, &mut rng, &law.mentions)?;
    }
    let end = drawing(&mut m, &mut rng, |m| m.scene(call.as_ref(), point.twice));
    let traced = m.around.traced.take().unwrap_or_default();
    let made = if let Some(Outside::Planned { made, .. }) = traced.outside { made } else { Vec::new() };
    (run.steps, run.stopped) = (traced.log, end.err().map(|h| halt_diag(h, ctx.lir)));
    run.look_ahead(ctx, &mut m, law);
    Ok(Followed { run, call, made })
}

impl<'l> Machine<'l> {
    fn scene(&mut self, call: Option<&Event<'l>>, twice: bool) -> Halted<'l, ()> {
        self.chooses();
        if let Some(call) = call {
            self.happens(call)?;
        } else {
            self.next_due()?;
        }
        self.steps_fit()?;
        self.runs_end()?;
        self.chooses();
        match call {
            _ if !twice => return Ok(()),
            Some(call) if self.lir.rule(call.rule).kind == RuleKind::Task => {
                self.happens(call)?;
            }
            _ => {
                let Some(last) = self.again().pop() else { return Ok(()) };
                self.deliver(&last)?;
            }
        }
        self.steps_fit()?;
        self.runs_end()
    }

    /// What waits runs and what sleeps goes on at its time, until no run is left.
    fn runs_end(&mut self) -> Halted<'l, ()> {
        for _ in 0..FOLLOWED {
            self.chooses();
            if let Some(first) = self.ready()?.first().cloned() {
                self.perform(&first)?;
            } else if self.is_a_run_asleep()? {
                self.next_due()?;
            } else {
                break;
            }
            self.steps_fit()?;
        }
        Ok(())
    }
}
