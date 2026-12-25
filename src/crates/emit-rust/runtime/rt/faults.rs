//! The faults of tasks that nobody has to list: for a law whose trace has a task that calls out, one call that leads to
//! such a run, followed to its end, and the same again with one thing going wrong.

use super::R;
use super::choice::{Passes, drawing, taken};
use super::law::{Executed, Laws, callable, look_ahead, random_call};
use super::program::Follow;
use super::rng::{Rng, seed_for};
use super::runner::Note;
use super::world::{Answer, Falls, Outside, Plan, next_due, what_is_due};

/// The calls that are tried, each from a start of its own; the first starts from the initial world, all of them from the
/// `@given` of a law that has one.
const SCENES: u32 = 4;
/// The calls to the outside of one scene that are made to go wrong.
const CALLS: usize = 8;
/// How much may happen after the call.
const FOLLOWED: u32 = 200;

/// Every call is answered.
const NOTHING: Plan = Plan { from: 0, on: false, how: Answer::Replies };

/// One trace whose faults are planned.
#[derive(Clone, Copy, Debug)]
struct Point {
    scene: u32,
    plan: Plan,
    /// What started the run comes twice.
    twice: bool,
}

/// What came of a point.
struct Followed<P: Passes> {
    run: Executed<P>,
    /// The call it began with.
    call: Option<P::Event>,
    /// Of each call to the outside, whether it can be lost.
    made: Vec<bool>,
}

/// The traces of law number `l` whose faults are planned.
pub fn planned<P: Passes>(laws: &Laws<'_, P>, l: usize) -> Vec<Follow<P>> {
    let mut points = Vec::new();
    for scene in 0..SCENES {
        let point = |plan, twice| Point { scene, plan, twice };
        // A scene that stops on the way has no calls that could go wrong; the drawn traces show why it stops.
        let Ok(Followed { made, .. }) = follow(laws, l, point(NOTHING, false)) else { continue };
        for (from, may_be_lost) in made.iter().copied().enumerate().take(CALLS) {
            let mut wrong = |on, how| points.push(point(Plan { from, on, how }, false));
            if may_be_lost {
                wrong(false, Answer::LosesReply);
                wrong(false, Answer::LosesRequest);
                wrong(true, Answer::LosesReply);
            }
            if P::passing()[l].crash {
                wrong(false, Answer::Crashes);
            }
        }
        if !made.is_empty() {
            points.push(point(NOTHING, true));
        }
    }
    let follow = |point| -> Follow<P> {
        Box::new(move |laws| follow(laws, l, point).map(|Followed { run, call, .. }| (run, call)))
    };
    points.into_iter().map(follow).collect()
}

/// The call of a scene and all that comes of it.
fn follow<P: Passes>(laws: &Laws<'_, P>, l: usize, point: Point) -> Result<Followed<P>, Note> {
    let (law, passing) = (&P::laws()[l], &P::passing()[l]);
    let seed = seed_for(laws.cfg.seed, &format!("{}#fault", law.name), u64::from(point.scene));
    let mut rng = Rng::new(seed);
    let mut m = laws.begun(seed)?;
    if point.scene > 0 {
        laws.lead(&mut m, &mut rng, law)?;
    }
    m.start_trace(l).map_err(|h| Note::of(&h))?;
    if let Some(traced) = &mut m.between().traced {
        traced.outside = Some(Outside::Planned { plan: point.plan, made: Vec::new() });
    }
    let mut run = Executed::at(m.world().clone(), m.clock());
    // Where only time starts the run nobody calls.
    let rule = rng.pick(&callable(&m, passing.calls_out)).copied();
    let call = rule.map(|rule| random_call(&mut m, &mut rng, &law.mentions, rule, None)).transpose()?;
    let is_task = rule.is_some_and(|rule| P::tasks().contains(&rule));
    let end = drawing(&mut m, &mut rng, |m| scene(m, call.as_ref(), point.twice, is_task));
    taken(&mut m, &mut run);
    let outside = m.between().traced.as_mut().and_then(|t| t.outside.take());
    let made = if let Some(Outside::Planned { made, .. }) = outside { made } else { Vec::new() };
    run.stopped = end.err().map(|h| Note::of(&h));
    look_ahead(&mut m, l, &mut run);
    Ok(Followed { run, call, made })
}

fn scene<P: Passes>(m: &mut P, call: Option<&P::Event>, twice: bool, is_task: bool) -> R<()> {
    match call {
        Some(call) => drop(m.drawn(call.clone(), P::begin)?),
        None => next_due(m)?,
    }
    runs_end(m)?;
    if !twice {
        return Ok(());
    }
    match call {
        Some(call) if is_task => drop(m.drawn(call.clone(), P::begin)?),
        _ => {
            let last = m.between().traced.as_mut().and_then(|t| t.again.pop());
            let Some(last) = last else { return Ok(()) };
            m.deliver(last)?;
        }
    }
    runs_end(m)
}

/// What waits runs and what sleeps goes on at its time, until no run is left.
fn runs_end<P: Passes>(m: &mut P) -> R<()> {
    for _ in 0..FOLLOWED {
        if let Some(first) = m.ready()?.into_iter().next() {
            m.perform(first)?;
        } else if what_is_due(m)?.iter().any(|(_, what)| P::falls(what) == Falls::Wake) {
            next_due(m)?;
        } else {
            break;
        }
    }
    Ok(())
}
