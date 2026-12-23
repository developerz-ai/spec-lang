//! Laws over random traces, drawn as the engine draws them: from a world the program reached or from any lawful one. A
//! law must hold of every prefix of a trace. One without a trace is asked of drawn values, as a property is.

use super::draw::{Draw, Mentions, SETS, sights};
use super::program::{Claim, LawBody, LawDecl, Program, TraceOf};
use super::rng::{Rng, seed_for};
use super::runner::{Config, Note, Start, Weight, decide};
use super::trace::{Reply, Step, Trace};
use super::{Int, R, Why, budget, digest};

/// Worlds drawn for one lawful start before a trace starts at a reached one.
const WORLD_TRIES: u32 = 200;

/// A call, its reply and its time.
pub type Turn<P> = (<P as Program>::Event, Reply<<P as Program>::Out>, Int);

/// One executed trace: the start world, then each call with its reply, its time and the world after it.
#[derive(Debug)]
pub struct Executed<P: Program> {
    steps: Vec<Turn<P>>,
    worlds: Vec<P::World>,
    /// Why the call after the last step has no reply. The steps before it are a trace all the same.
    pub stopped: Option<Note>,
}

impl<P: Program> Executed<P> {
    pub fn at(world: P::World) -> Self {
        Executed { steps: Vec::new(), worlds: vec![world], stopped: None }
    }

    /// One more step, and the world after it.
    pub fn push(&mut self, event: P::Event, reply: Reply<P::Out>, at: Int, world: P::World) {
        self.steps.push((event, reply, at));
        self.worlds.push(world);
    }

    pub fn steps(&self) -> &[Turn<P>] {
        &self.steps
    }

    /// The trace of its first `n` steps.
    fn trace(&self, n: usize) -> TraceOf<P> {
        let around = self.worlds.iter().zip(self.worlds.iter().skip(1));
        let steps = self.steps.iter().take(n).zip(around).map(|((event, reply, at), (before, after))| Step {
            event: event.clone(),
            reply: reply.clone(),
            before: before.clone(),
            after: after.clone(),
            at: *at,
        });
        Trace { steps: steps.collect(), states: self.worlds.iter().take(n + 1).cloned().collect() }
    }
}

/// What a law is judged on: a run, or two that begin in one world.
#[derive(Debug)]
pub struct Runs<P: Program> {
    pub first: Executed<P>,
    pub second: Option<Executed<P>>,
    /// How many steps each has wherever the law is asked: on every prefix of one, and of two as far as they had come
    /// after each turn.
    pub ends: Vec<(usize, usize)>,
}

impl<P: Program> Runs<P> {
    fn one(first: Executed<P>) -> Self {
        let ends = (0..=first.steps.len()).map(|n| (n, 0)).collect();
        Runs { first, second: None, ends }
    }

    fn all(&self) -> impl Iterator<Item = &Executed<P>> {
        std::iter::once(&self.first).chain(&self.second)
    }

    /// The traces at a place, in the order the law names them.
    fn at(&self, (a, b): (usize, usize)) -> [TraceOf<P>; 2] {
        [self.first.trace(a), self.second.as_ref().map_or_else(Trace::none, |second| second.trace(b))]
    }
}

struct Laws<'s, P> {
    cfg: Config,
    start: &'s Start<P>,
    /// At the world of the law's `@given`, where every trace of it starts.
    given: Option<P>,
}

/// Why a law does not hold.
enum How {
    False,
    /// It gives no `bool`: a failure, an error, a hole.
    Stopped(Note),
}

impl How {
    /// `None` when it holds.
    fn of(answer: R<bool>) -> Option<How> {
        match answer {
            Ok(true) => None,
            Ok(false) => Some(How::False),
            Err(h) => Some(How::Stopped(match h.why() {
                Why::Fail(f) => Note::new("F-LAW", format!("the law failed with {} instead of giving a Bool", f.name)),
                _ => Note::of(&h),
            })),
        }
    }

    fn weight(&self) -> Weight {
        match self {
            How::False => Weight::Failed,
            How::Stopped(note) => note.weight(),
        }
    }
}

/// A drawn start world, and the law with the parameters with which it stops there, when it does.
type Drawn<P> = (<P as Program>::World, Option<LawBody<P>>);

/// What the laws that narrow the starts of a law say of a world.
enum Admitted<P: Program> {
    /// The one with this number is false of it.
    No(usize),
    /// With the parameters, if any, with which the law itself stops there.
    Yes(Option<LawBody<P>>),
}

/// Law number `l` on every trace: its digest, or why the trace that speaks for it breaks it. `given`: at the world of its
/// `@given`.
pub(super) fn run<P: Program>(start: &Start<P>, cfg: Config, l: usize, given: Option<P>) -> Result<u64, Note> {
    let laws = Laws { cfg, start, given };
    laws.is_allowed(l)?;
    decide(cfg.traces, |i, seen| laws.one(l, i, seen))
}

/// A law without a trace: each of its runs asks it once, in the initial world, with values drawn from the seed of the law
/// and the run's number. Without a parameter there is one way to ask.
pub(super) fn claim<P: Program>(
    start: &Start<P>,
    cfg: Config,
    law: &'static str,
    has_params: bool,
    draw: impl Fn(&mut P, &mut Rng) -> R<Claim<P>>,
) -> Result<u64, Note> {
    decide(if has_params { cfg.runs } else { 1 }, |run, seen| {
        let seed = seed_for(cfg.seed, law, u64::from(run));
        let mut m = start.machine()?;
        let (body, seen) = digest::record(seen, || draw(&mut m, &mut Rng::new(seed)));
        let body = body.map_err(|h| Note::of_gen(&h))?;
        match How::of(body(&mut start.machine()?)) {
            None => Ok(seen),
            Some(How::False) => Err(Note::new("F-LAW", format!("law {law} is false in run {run}, seed {seed}"))),
            Some(How::Stopped(note)) => Err(note),
        }
    })
}

/// Whether a stored world meets the laws that bind one.
pub fn lawful<P: Program>(world: &P::World) -> bool {
    let start = Start::<P>::new();
    let laws = Laws { cfg: Config::default(), start: &start, given: None };
    let alone = Executed::<P>::at(world.clone());
    P::laws().iter().filter(|law| law.binds_stored).all(|law| {
        let body = laws.others(law, &law.mentions, &alone, &mut Rng::new(0));
        body.is_ok_and(|body| laws.ask(&body, [alone.trace(0), Trace::none()]).is_none())
    })
}

impl<P: Program> Laws<'_, P> {
    /// The world of a `@given`: no law that narrows the starts is false of it, and nothing is under way there that the
    /// traces cannot go on with.
    fn is_allowed(&self, l: usize) -> Result<(), Note> {
        let (laws, Some(m)) = (P::laws(), &self.given) else { return Ok(()) };
        if let Admitted::No(under) = self.admits(l, m.world(), &mut Rng::new(0))? {
            let what = format!("law {} is false of the world this `@given` makes", laws[under].name);
            return Err(Note::new("E-WORLD", what));
        }
        m.stray(l).map_or(Ok(()), |task| {
            Err(Note::new("E-OPEN", format!("{task} waits in this world, and {} does not trace it", laws[l].name)))
        })
    }

    fn one(&self, l: usize, i: u32, seen: u64) -> Result<u64, Note> {
        let law = &P::laws()[l];
        let seed = seed_for(self.cfg.seed, law.name, u64::from(i));
        let mut rng = Rng::new(seed);
        let drawn = if self.given.is_none() && i % 2 == 1 { self.lawful_world(&mut rng, l)? } else { None };
        let assumed = drawn.is_some() && law.starts_under.contains(&l);
        let (world, stops_with) = drawn.unzip();
        let runs = self.execute(&mut rng, l, i, world)?;
        let (bodies, seen) = digest::record(seen, || {
            for run in runs.all() {
                run.trace(run.steps.len()).steps.iter().for_each(digest::shown);
                run.worlds.last().into_iter().for_each(P::digest_world);
            }
            match stops_with.flatten() {
                Some(body) => Ok(vec![body]),
                None => (0..sets(law)).map(|_| self.others(law, &law.mentions, &runs.first, &mut rng)).collect(),
            }
        });
        let mut worst: Option<(usize, How)> = None;
        for body in &bodies? {
            match self.shortest_break(law, body, &runs) {
                // The start was drawn before the law's other parameters. Where one set of them refutes it, that world was
                // never allowed, and nothing that came of it counts.
                Some((0, How::False)) if assumed => return Ok(seen),
                Some(found) if worst.as_ref().is_none_or(|(_, w)| w.weight() < found.1.weight()) => worst = Some(found),
                _ => {}
            }
        }
        match worst {
            Some((n, How::False)) => {
                let of = if runs.second.is_some() { "turn(s) of the pair" } else { "step(s) of trace" };
                let message = format!("law {} is false after {n} {of} {i}, seed {seed}", law.name);
                return Err(Note::new("F-LAW", message));
            }
            Some((_, How::Stopped(note))) => return Err(note),
            None => {}
        }
        // Of a trace that stopped nothing more is known.
        let stopped = runs.first.stopped.or_else(|| runs.second.and_then(|second| second.stopped));
        stopped.map_or(Ok(seen), Err)
    }

    /// The law at every place, the start included. Of those that break it the heaviest, then the first, with its number.
    fn shortest_break(&self, law: &LawDecl<P>, body: &LawBody<P>, runs: &Runs<P>) -> Option<(usize, How)> {
        if law.whole_decides && self.ask(body, runs.at((runs.first.steps.len(), 0))).is_none() {
            return None;
        }
        let mut found: Option<(usize, How)> = None;
        for (n, at) in runs.ends.iter().enumerate() {
            let Some(how) = self.ask(body, runs.at(*at)) else { continue };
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

    /// Why the law does not hold of its traces.
    fn ask(&self, body: &LawBody<P>, [trace, beside]: [TraceOf<P>; 2]) -> Option<How> {
        let mut m = match self.start.machine() {
            Ok(m) => m,
            Err(note) => return Some(How::Stopped(note)),
        };
        How::of(body(&mut m, trace, beside))
    }

    /// One set of the parameters besides the trace, drawn with one of its worlds in reach and the call that led there.
    /// `mentions` are those of the law that is checked, also where `law` only narrows its starts.
    fn others(
        &self,
        law: &LawDecl<P>,
        mentions: &Mentions<P>,
        run: &Executed<P>,
        rng: &mut Rng,
    ) -> Result<LawBody<P>, Note> {
        let mut m = self.start.machine()?;
        let at = if law.has_params { Some(rng.count(run.worlds.len() as u64)) } else { None };
        let there = sights::<P>(|seen| {
            let Some(at) = at else { return };
            let call = at.checked_sub(1).and_then(|before| run.steps.get(before));
            call.into_iter().for_each(|(event, ..)| P::see_event(event, seen));
            run.worlds.get(at).into_iter().for_each(|world| P::see_world(world, seen));
        });
        (law.draw)(&mut m, &mut Draw::new(rng, mentions, there)).map_err(|h| Note::of_gen(&h))
    }

    /// A world drawn from the states' declared types on which none of the laws that narrow the starts of law `l` is false.
    /// Only a clean `false` says no: where the law itself stops, it is judged on that world with those parameters.
    fn lawful_world(&self, rng: &mut Rng, l: usize) -> Result<Option<Drawn<P>>, Note> {
        let mut m = self.start.machine()?;
        let mentions = &P::laws()[l].mentions;
        let initial = sights::<P>(|seen| P::see_world(m.world(), seen));
        for attempt in 0..WORLD_TRIES {
            let rng = &mut Rng::new(rng.next_u64());
            let mut draw = Draw::new(rng, mentions, initial.clone());
            let world = m.random_world(&mut draw, attempt == 0).map_err(|h| Note::of_gen(&h))?;
            if let Admitted::Yes(stops_with) = self.admits(l, &world, rng)? {
                return Ok(Some((world, stops_with)));
            }
        }
        Ok(None)
    }

    /// Asks the laws that narrow the starts of law `l`, in their order, each with its sets of parameters; the first
    /// `false` ends it.
    fn admits(&self, l: usize, world: &P::World, rng: &mut Rng) -> Result<Admitted<P>, Note> {
        let of = &P::laws()[l];
        let alone = Executed::<P>::at(world.clone());
        let mut stops_with = None;
        for &under in of.starts_under {
            let law = &P::laws()[under];
            for _ in 0..sets(law) {
                let body = digest::unheard(|| self.others(law, &of.mentions, &alone, rng))?;
                match self.ask(&body, [alone.trace(0), Trace::none()]) {
                    None => {}
                    Some(How::False) => return Ok(Admitted::No(under)),
                    Some(How::Stopped(_)) if under == l && stops_with.is_none() => stops_with = Some(body),
                    Some(How::Stopped(_)) => {}
                }
            }
        }
        Ok(Admitted::Yes(stops_with))
    }

    /// Trace `i` of law `l`, and the one beside it where the law compares two: from `start`, from the world of the law's
    /// `@given`, or from where random calls of its start rules lead.
    fn execute(&self, rng: &mut Rng, l: usize, i: u32, start: Option<P::World>) -> Result<Runs<P>, Note> {
        let stopped = |h| Note::of(&h);
        let law = &P::laws()[l];
        let mut m = self.given.clone().map_or_else(|| self.start.machine(), Ok)?;
        budget::refill();
        m.prepare(self.cfg.seed, Some((law.name, i)));
        match start {
            Some(world) => m.stand(world).map_err(stopped)?,
            None if self.given.is_some() => {}
            None => {
                let calls = rng.below(u64::from(self.cfg.prefix) + 1);
                // Where every rule of the modules reaches a foreign body, only the initial world is known to be reached.
                for _ in 0..if law.start.is_empty() { 0 } else { calls } {
                    let event = random_event(&mut m, rng, &law.mentions, law.start)?;
                    m.lead(rng, event).map_err(stopped)?;
                }
            }
        }
        m.start_trace(l).map_err(stopped)?;
        if let Some(compares) = law.compares {
            let seed = seed_for(self.cfg.seed, &format!("{}#world", law.name), u64::from(i));
            return compares(m, rng, law, self.cfg.steps, seed);
        }
        let mut run = Executed::at(m.world().clone());
        for _ in 0..self.cfg.steps {
            match m.next(rng, l, &mut run) {
                Ok(true) => {}
                Ok(false) => break,
                Err(note) => {
                    run.stopped = Some(note);
                    break;
                }
            }
        }
        Ok(Runs::one(run))
    }
}

/// How many sets of its other parameters a law is asked with. Without any there is one way to ask.
fn sets<P: Program>(law: &LawDecl<P>) -> usize {
    if law.has_params { SETS } else { 1 }
}

/// A call that is drawn, and the step that it is when somebody may make it.
pub(super) fn step<P: Program>(m: &mut P, event: P::Event, run: &mut Executed<P>) -> Result<(), Note> {
    let made = m.drawn(event, |m, event| Ok((m.call(&event)?, event))).map_err(|h| Note::of(&h))?;
    if let Some((reply, event)) = made {
        run.push(event, reply, 0, m.world().clone());
    }
    Ok(())
}

/// A call of one of the rules, its arguments drawn among what the world holds.
pub(super) fn random_event<P: Program>(
    m: &mut P,
    rng: &mut Rng,
    mentions: &Mentions<P>,
    rules: &[usize],
) -> Result<P::Event, Note> {
    let Some(&rule) = rng.pick(rules) else {
        return Err(Note::new("E-GEN", "a trace with no rules"));
    };
    let there = sights::<P>(|seen| P::see_world(m.world(), seen));
    m.random_event(&mut Draw::new(rng, mentions, there), rule).map_err(|h| Note::of_gen(&h))
}
