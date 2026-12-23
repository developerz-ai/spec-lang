//! Laws over random traces, drawn as the engine draws them: from a world the program reached or from any lawful one.

use super::program::{LawBody, LawDecl, Program, TraceOf};
use super::rng::{Rng, seed_for};
use super::runner::{Config, Note, Start};
use super::trace::{Reply, Step, Trace};
use super::{Why, digest};

/// Worlds drawn for one lawful start before a trace starts at a reached one.
const WORLD_TRIES: u32 = 200;

/// One executed trace: the start world, then each call with its reply and the world after it.
struct Executed<P: Program> {
    steps: Vec<(P::Event, Reply<P::Out>)>,
    worlds: Vec<P::World>,
}

impl<P: Program> Executed<P> {
    fn at(world: P::World) -> Self {
        Executed { steps: Vec::new(), worlds: vec![world] }
    }

    /// The trace of its first `n` steps.
    fn trace(&self, n: usize) -> TraceOf<P> {
        let around = self.worlds.iter().zip(self.worlds.iter().skip(1));
        let steps = self.steps.iter().take(n).zip(around).map(|((event, reply), (before, after))| Step {
            event: event.clone(),
            reply: reply.clone(),
            before: before.clone(),
            after: after.clone(),
        });
        Trace { steps: steps.collect(), states: self.worlds.iter().take(n + 1).cloned().collect() }
    }
}

struct Laws<'s, P> {
    cfg: Config,
    start: &'s Start<P>,
}

/// Law number `l` on every trace: its digest, or why the first trace it does not hold on breaks it.
pub(super) fn run<P: Program>(start: &Start<P>, cfg: Config, l: usize) -> Result<u64, Note> {
    let laws = Laws { cfg, start };
    let law = &P::laws()[l];
    (0..cfg.traces).try_fold(digest::EMPTY, |seen, i| laws.one(law, i, seen))
}

/// Whether every law of the program holds on this world alone, other parameters drawn from seed 0: what a world
/// read from outside (a store) must meet.
pub fn lawful<P: Program>(world: &P::World) -> bool {
    let start = Start::<P>::new();
    let laws = Laws { cfg: Config::default(), start: &start };
    laws.all_hold(world.clone(), &mut Rng::new(0)).unwrap_or(false)
}

impl<P: Program> Laws<'_, P> {
    fn one(&self, law: &LawDecl<P>, i: u32, seen: u64) -> Result<u64, Note> {
        let seed = seed_for(self.cfg.seed, law.name, u64::from(i));
        let mut rng = Rng::new(seed);
        let drawn = if i % 2 == 1 { self.lawful_world(&mut rng)? } else { None };
        let from_drawn = drawn.is_some();
        let run = self.execute(&mut rng, law, drawn)?;
        let whole = run.trace(run.steps.len());
        let (body, seen) = digest::record(seen, || {
            whole.steps.iter().for_each(digest::shown);
            whole.states.last().into_iter().for_each(P::digest_world);
            self.others(law, &run, &mut rng)
        });
        let body = body?;
        if self.holds(&body, whole)? {
            return Ok(seen);
        }
        // A drawn start on which the law gives anything but `true` with these parameters was never one the program
        // allows: no evidence either way.
        if from_drawn && !matches!(self.holds(&body, run.trace(0)), Ok(true)) {
            return Ok(seen);
        }
        Err(Note::new("F-LAW", format!("law {} is false on trace {i}, seed {seed}", law.name)))
    }

    fn holds(&self, body: &LawBody<P>, trace: TraceOf<P>) -> Result<bool, Note> {
        let mut m = self.start.machine()?;
        body(&mut m, trace).map_err(|h| match h.why() {
            Why::Fail(f) => Note::new("F-LAW", format!("the law failed with {} instead of giving a Bool", f.name)),
            _ => Note::of(&h),
        })
    }

    /// The parameters besides the trace, drawn with pools of every world of the trace.
    fn others(&self, law: &LawDecl<P>, run: &Executed<P>, rng: &mut Rng) -> Result<LawBody<P>, Note> {
        let mut m = self.start.machine()?;
        (law.draw)(&mut m, rng, &P::pools(&run.worlds)).map_err(|h| Note::of_gen(&h))
    }

    /// A world drawn from the states' declared types on which every law holds at the start.
    fn lawful_world(&self, rng: &mut Rng) -> Result<Option<P::World>, Note> {
        let mut m = self.start.machine()?;
        for _ in 0..WORLD_TRIES {
            let world = m.random_world(rng).map_err(|h| Note::of_gen(&h))?;
            if self.all_hold(world.clone(), rng)? {
                return Ok(Some(world));
            }
        }
        Ok(None)
    }

    fn all_hold(&self, world: P::World, rng: &mut Rng) -> Result<bool, Note> {
        let run = Executed::at(world);
        for law in P::laws() {
            let body = digest::unheard(|| self.others(law, &run, rng))?;
            // A law that halts does not hold; whether that is red is for its own check to say.
            if !self.holds(&body, run.trace(0)).unwrap_or(false) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn execute(&self, rng: &mut Rng, law: &LawDecl<P>, start: Option<P::World>) -> Result<Executed<P>, Note> {
        let mut m = self.start.machine()?;
        match start {
            Some(world) => m.set_world(world),
            None => {
                for _ in 0..rng.below(u64::from(self.cfg.prefix) + 1) {
                    let e = random_event(&mut m, rng, law.start)?;
                    // A refused call leaves the world as it was: the next one goes on from there.
                    let _ = m.call(&e).map_err(|h| Note::of(&h))?;
                }
            }
        }
        let mut run = Executed::at(m.world().clone());
        for _ in 0..self.cfg.steps {
            let e = random_event(&mut m, rng, law.traced)?;
            let reply = m.call(&e).map_err(|h| Note::of(&h))?;
            run.steps.push((e, reply.into()));
            run.worlds.push(m.world().clone());
        }
        Ok(run)
    }
}

fn random_event<P: Program>(m: &mut P, rng: &mut Rng, rules: &[usize]) -> Result<P::Event, Note> {
    let Some(&rule) = rng.pick(rules) else {
        return Err(Note::new("E-GEN", "a trace with no rules"));
    };
    let pools = P::pools(std::slice::from_ref(m.world()));
    m.random_event(rng, &pools, rule).map_err(|h| Note::of_gen(&h))
}
