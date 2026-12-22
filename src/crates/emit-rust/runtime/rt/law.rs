//! Laws over random traces, drawn as the engine draws them: from a world the program reached or from any lawful one. A
//! law must hold of every prefix of a trace.

use super::program::{LawBody, LawDecl, Program, TraceOf};
use super::rng::{Rng, seed_for};
use super::runner::{Config, Note, Start, Weight, decide};
use super::trace::{Reply, Step, Trace};
use super::{Why, digest};

/// Worlds drawn for one lawful start before a trace starts at a reached one.
const WORLD_TRIES: u32 = 200;

/// One executed trace: the start world, then each call with its reply and the world after it.
struct Executed<P: Program> {
    steps: Vec<(P::Event, Reply<P::Out>)>,
    worlds: Vec<P::World>,
    /// Why the call after the last step has no reply. The steps before it are a trace all the same.
    stopped: Option<Note>,
}

impl<P: Program> Executed<P> {
    fn at(world: P::World) -> Self {
        Executed { steps: Vec::new(), worlds: vec![world], stopped: None }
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

/// Why a law does not hold of a trace.
enum How {
    False,
    /// It gives no `bool`: a failure, an error, a hole.
    Stopped(Note),
}

impl How {
    fn weight(&self) -> Weight {
        match self {
            How::False => Weight::Failed,
            How::Stopped(note) => note.weight(),
        }
    }
}

/// A drawn start world, and the law with the parameters with which it stops there, when it does.
type Drawn<P> = (<P as Program>::World, Option<LawBody<P>>);

/// Law number `l` on every trace: its digest, or why the trace that speaks for it breaks it.
pub(super) fn run<P: Program>(start: &Start<P>, cfg: Config, l: usize) -> Result<u64, Note> {
    let laws = Laws { cfg, start };
    decide(cfg.traces, |i, seen| laws.one(l, i, seen))
}

/// Whether a stored world meets the laws that bind one.
pub fn lawful<P: Program>(world: &P::World) -> bool {
    let start = Start::<P>::new();
    let laws = Laws { cfg: Config::default(), start: &start };
    let alone = Executed::<P>::at(world.clone());
    P::laws().iter().filter(|law| law.binds_stored).all(|law| {
        let body = laws.others(law, &alone, &mut Rng::new(0));
        body.is_ok_and(|body| laws.ask(&body, alone.trace(0)).is_none())
    })
}

impl<P: Program> Laws<'_, P> {
    fn one(&self, l: usize, i: u32, seen: u64) -> Result<u64, Note> {
        let law = &P::laws()[l];
        let seed = seed_for(self.cfg.seed, law.name, u64::from(i));
        let mut rng = Rng::new(seed);
        let drawn = if i % 2 == 1 { self.lawful_world(&mut rng, l)? } else { None };
        let assumed = drawn.is_some() && law.starts_under.contains(&l);
        let (world, stops_with) = drawn.unzip();
        let run = self.execute(&mut rng, law, world)?;
        let (body, seen) = digest::record(seen, || {
            run.trace(run.steps.len()).steps.iter().for_each(digest::shown);
            run.worlds.last().into_iter().for_each(P::digest_world);
            self.others(law, &run, &mut rng)
        });
        let body = match stops_with.flatten() {
            Some(body) => body,
            None => body?,
        };
        match self.shortest_break(law, &body, &run) {
            // The start was drawn before the law's other parameters. Where they refute it, no rule was judged.
            Some((0, How::False)) if assumed => {}
            Some((n, How::False)) => {
                let message = format!("law {} is false after {n} step(s) of trace {i}, seed {seed}", law.name);
                return Err(Note::new("F-LAW", message));
            }
            Some((_, How::Stopped(note))) => return Err(note),
            None => {}
        }
        // Of a trace that stopped nothing more is known.
        run.stopped.map_or(Ok(seen), Err)
    }

    /// The law on every prefix, the empty one included. Of those that break it the heaviest, then the shortest, with the
    /// number of its steps.
    fn shortest_break(&self, law: &LawDecl<P>, body: &LawBody<P>, run: &Executed<P>) -> Option<(usize, How)> {
        let steps = run.steps.len();
        if law.whole_decides && self.ask(body, run.trace(steps)).is_none() {
            return None;
        }
        let mut found: Option<(usize, How)> = None;
        for n in 0..=steps {
            let Some(how) = self.ask(body, run.trace(n)) else { continue };
            let weight = how.weight();
            if found.as_ref().is_none_or(|(_, f)| f.weight() < weight) {
                found = Some((n, how));
            }
            if weight == Weight::Failed {
                break;
            }
        }
        found
    }

    /// Why the law does not hold of a trace.
    fn ask(&self, body: &LawBody<P>, trace: TraceOf<P>) -> Option<How> {
        let mut m = match self.start.machine() {
            Ok(m) => m,
            Err(note) => return Some(How::Stopped(note)),
        };
        match body(&mut m, trace) {
            Ok(true) => None,
            Ok(false) => Some(How::False),
            Err(h) => Some(How::Stopped(match h.why() {
                Why::Fail(f) => Note::new("F-LAW", format!("the law failed with {} instead of giving a Bool", f.name)),
                _ => Note::of(&h),
            })),
        }
    }

    /// The parameters besides the trace, drawn with pools of every world of the trace.
    fn others(&self, law: &LawDecl<P>, run: &Executed<P>, rng: &mut Rng) -> Result<LawBody<P>, Note> {
        let mut m = self.start.machine()?;
        (law.draw)(&mut m, rng, &P::pools(&run.worlds)).map_err(|h| Note::of_gen(&h))
    }

    /// A world drawn from the states' declared types on which none of the laws the starts of law `l` are under is false.
    /// Only a clean `false` says no: where the law itself stops, it is judged on that world with those parameters.
    fn lawful_world(&self, rng: &mut Rng, l: usize) -> Result<Option<Drawn<P>>, Note> {
        let mut m = self.start.machine()?;
        'worlds: for _ in 0..WORLD_TRIES {
            let world = m.random_world(rng).map_err(|h| Note::of_gen(&h))?;
            let alone = Executed::<P>::at(world.clone());
            let mut stops_with = None;
            for &under in P::laws()[l].starts_under {
                let body = digest::unheard(|| self.others(&P::laws()[under], &alone, rng))?;
                match self.ask(&body, alone.trace(0)) {
                    None => {}
                    Some(How::False) => continue 'worlds,
                    Some(How::Stopped(_)) if under == l => stops_with = Some(body),
                    Some(How::Stopped(_)) => {}
                }
            }
            return Ok(Some((world, stops_with)));
        }
        Ok(None)
    }

    fn execute(&self, rng: &mut Rng, law: &LawDecl<P>, start: Option<P::World>) -> Result<Executed<P>, Note> {
        let mut m = self.start.machine()?;
        match start {
            Some(world) => m.set_world(world),
            None => {
                let calls = rng.below(u64::from(self.cfg.prefix) + 1);
                // Where every rule of the modules reaches a foreign body, only the initial world is known to be reached.
                for _ in 0..if law.start.is_empty() { 0 } else { calls } {
                    let e = random_event(&mut m, rng, law.start)?;
                    // A refused call leaves the world as it was: the next one goes on from there.
                    let _ = m.call(&e).map_err(|h| Note::of(&h))?;
                }
            }
        }
        let mut run = Executed::at(m.world().clone());
        for _ in 0..self.cfg.steps {
            let e = random_event(&mut m, rng, law.traced)?;
            match m.call(&e) {
                Ok(reply) => run.steps.push((e, reply.into())),
                Err(h) => {
                    run.stopped = Some(Note::of(&h));
                    break;
                }
            }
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
