//! The check runner: every check of the program, with the engine's verdicts. A `@cases` row, a scenario (its `@given`
//! world, then its steps), a property (generated arguments, the lowest failing run decides) and a law (`law.rs`).

use super::draw::{Draw, Mentions, sights};
use super::program::{Body, Given, Program, What};
use super::rng::{Rng, seed_for};
use super::{Halt, R, Show, Why, budget, digest, settle};
use std::collections::BTreeMap;
use std::rc::Rc;

/// Counts and the base seed, as `spec-lang test` takes them.
#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub seed: u64,
    pub runs: u32,
    pub traces: u32,
    pub steps: u32,
    pub prefix: u32,
}

impl Default for Config {
    fn default() -> Self {
        Config { seed: 0, runs: 100, traces: 200, steps: 40, prefix: 10 }
    }
}

/// Which checks one process runs: those whose number `k` has `k % of == index`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shard {
    pub index: usize,
    pub of: usize,
}

impl Shard {
    pub const ALL: Shard = Shard { index: 0, of: 1 };

    pub fn has(self, k: usize) -> bool {
        k % self.of == self.index
    }
}

/// Why a check did not pass.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub code: &'static str,
    pub message: String,
}

impl Note {
    pub(super) fn new(code: &'static str, message: impl Into<String>) -> Self {
        Note { code, message: message.into() }
    }

    pub(super) fn of(h: &Halt) -> Self {
        let message = match h.why() {
            Why::Fail(f) => format!("failed with {}", f.show()),
            _ => h.message(),
        };
        Note { code: h.code(), message }
    }

    /// A halt while generating: a failure there is an unmet claim.
    pub(super) fn of_gen(h: &Halt) -> Self {
        match h.why() {
            Why::Fail(f) => Note::new("E-GEN", format!("a claim failed with {} while generating", f.name)),
            _ => Note::of(h),
        }
    }
}

/// How much a run that did not pass says of its check. The heavier is the greater.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Weight {
    /// It reached a foreign body: a backend's app can still look.
    Foreign,
    Hole,
    Failed,
}

impl Note {
    pub(super) fn weight(&self) -> Weight {
        match self.code {
            "B-FOREIGN" => Weight::Foreign,
            "F-BLOCKED" => Weight::Hole,
            _ => Weight::Failed,
        }
    }
}

/// `run` for each number below `n`, each going on from the digest before it: the digest after the last, or of the notes
/// of those that did not pass the heaviest, then the lowest. Nothing outweighs a failure, so the first is the last.
pub(super) fn decide(n: u32, mut run: impl FnMut(u32, u64) -> Result<u64, Note>) -> Result<u64, Note> {
    let mut seen = digest::EMPTY;
    let mut found: Option<Note> = None;
    for i in 0..n {
        match run(i, seen) {
            Ok(digest) => seen = digest,
            Err(note) if note.weight() == Weight::Failed => return Err(note),
            Err(note) if found.as_ref().is_none_or(|f| f.weight() < note.weight()) => found = Some(note),
            Err(_) => {}
        }
    }
    found.map_or(Ok(seen), Err)
}

/// One check's result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// What it saw (`digest.rs`).
    Pass {
        digest: u64,
    },
    Fail(Note),
    Blocked(Note),
}

impl Verdict {
    fn of(end: Result<u64, Note>) -> Self {
        match end {
            Ok(digest) => Verdict::Pass { digest },
            Err(note) if note.weight() == Weight::Failed => Verdict::Fail(note),
            Err(note) => Verdict::Blocked(note),
        }
    }

    /// Blocked by a foreign body, which only a backend's app runs: not red.
    pub fn is_green(&self) -> bool {
        match self {
            Verdict::Pass { .. } => true,
            Verdict::Blocked(n) => n.code == "B-FOREIGN",
            Verdict::Fail(_) => false,
        }
    }
}

/// The end of a run of a test that held.
#[derive(Clone, Debug)]
struct End<P: Program> {
    machine: Rc<P>,
    digest: u64,
}

type Run<P> = Result<End<P>, Note>;

/// The machine at the initial world, made once; every run starts from a copy of it with a full budget.
#[derive(Debug)]
pub(super) struct Start<P>(R<P>);

impl<P: Program> Start<P> {
    pub(super) fn new() -> Self {
        budget::refill();
        Start(P::start())
    }

    pub(super) fn machine(&self) -> Result<P, Note> {
        budget::refill();
        self.0.clone().map_err(|h| Note::of(&h))
    }
}

struct Runner<P: Program> {
    cfg: Config,
    start: Start<P>,
    /// End worlds of tests without parameters, remembered: a test is also what `@given` may name.
    ends: BTreeMap<usize, Run<P>>,
    /// The tests whose `@given` worlds are being made.
    open: Vec<usize>,
}

fn differ<P: Program>(test: usize) -> Note {
    let name = P::tests()[test].name;
    Note::new("E-WORLD", format!("`{name}` and an item of the `@given` before it leave different worlds"))
}

impl<P: Program> Runner<P> {
    fn end_of(&mut self, t: usize) -> Run<P> {
        if let Some(r) = self.ends.get(&t) {
            return r.clone();
        }
        let r = self.run_test(t, Box::new(P::tests()[t].run), digest::EMPTY);
        self.ends.insert(t, r.clone());
        r
    }

    /// A fresh machine at a test's `@given` world.
    fn given(&mut self, t: usize) -> Result<P, Note> {
        self.start_of(Some(t), P::tests()[t].given)
    }

    /// A fresh machine at the world that `given` makes, written on the test `of`, or on a law.
    fn start_of(&mut self, of: Option<usize>, given: &[Given<P>]) -> Result<P, Note> {
        let mut m = self.start.machine()?;
        m.prepare(self.cfg.seed, None);
        let mut own = Vec::new();
        for g in given {
            let Given::Answer(handler, begin) = g else { continue };
            begin(&mut m).map_err(|h| Note::of(&h))?;
            own.push(*handler);
        }
        for g in given {
            match g {
                Given::Answer(..) => {}
                Given::State(set) => set(&mut m).map_err(|h| Note::of(&h))?,
                Given::Test(parent) => {
                    let end = self.parent(of, *parent)?;
                    self.take_over(&mut m, &end, &own, *parent)?;
                    m.go_on(&*end);
                }
                Given::Join(parent, put) => {
                    let end = self.parent(of, *parent)?;
                    self.take_over(&mut m, &end, &own, *parent)?;
                    settle(put(&mut m, &end)).map_err(|h| Note::of(&h))?.map_err(|_| differ::<P>(*parent))?;
                }
            }
        }
        budget::refill();
        Ok(m)
    }

    /// What the handlers were told in the test `of` goes on in `m`, but for those of the numbers `own`.
    fn take_over(&self, m: &mut P, end: &P, own: &[usize], of: usize) -> Result<(), Note> {
        let began = self.start.0.as_ref().map_err(Note::of)?;
        if m.take_over(end, began, own) { Ok(()) } else { Err(differ::<P>(of)) }
    }

    /// The end of `parent`, which the test `of`, or a law, starts from.
    fn parent(&mut self, of: Option<usize>, parent: usize) -> Result<Rc<P>, Note> {
        let refused = |message: &str| Err(Note::new("E-TYPE-MISMATCH", message));
        if self.open.contains(&parent) || Some(parent) == of {
            return refused("`@given` tests form a cycle");
        }
        let decl = &P::tests()[parent];
        if decl.has_params {
            return refused("`@given` names a test with parameters; it has no one end world");
        }
        let depth = self.open.len();
        self.open.extend(of);
        let end = self.end_of(parent);
        self.open.truncate(depth);
        match end {
            Ok(end) => Ok(end.machine),
            Err(n) if n.weight() == Weight::Foreign => {
                let message = format!("blocked by {}, which reached a foreign body", decl.name);
                Err(Note { message, ..n })
            }
            Err(_) => Err(Note::new("F-BLOCKED", format!("blocked by {}", decl.name))),
        }
    }

    /// Runs a test's steps on its `@given` world; its lines go after the ones `from` stands for.
    fn run_test(&mut self, t: usize, body: Body<P>, from: u64) -> Run<P> {
        let mut m = self.given(t)?;
        let (ended, digest) = digest::record(from, || -> R<()> {
            body(&mut m)?;
            P::digest_world(m.world());
            Ok(())
        });
        ended.map(|()| End { machine: Rc::new(m), digest }).map_err(|h| Note::of(&h))
    }

    fn check(&mut self, what: &What<P>) -> Verdict {
        Verdict::of(match what {
            What::Case(row) => self.case(*row),
            What::TestCase { test, args } => self.test_case(*test, *args),
            What::Test(t) => self.end_of(*t).map(|end| end.digest),
            What::Property { test, mentions, draw } => self.property(*test, mentions, *draw),
            What::Law(l) => self.law(*l),
            What::Claim { law, has_params, mentions, draw } => {
                super::law::claim(&self.start, self.cfg, law, *has_params, |m, rng| {
                    draw(m, &mut Draw::new(rng, mentions, sights::<P>(|_| {})))
                })
            }
        })
    }

    fn law(&mut self, l: usize) -> Result<u64, Note> {
        let given = P::laws()[l].given;
        let given = if given.is_empty() { None } else { Some(self.start_of(None, given)?) };
        super::law::run(&self.start, self.cfg, l, given)
    }

    fn case(&self, row: fn(&mut P) -> R<()>) -> Result<u64, Note> {
        let mut m = self.start.machine()?;
        let (held, digest) = digest::record(digest::EMPTY, || row(&mut m));
        held.map(|()| digest).map_err(|h| Note::of(&h))
    }

    /// A row of a test: its arguments are evaluated on the test's `@given` world, then the test runs on another.
    fn test_case(&mut self, t: usize, args: fn(&mut P) -> R<Body<P>>) -> Result<u64, Note> {
        let body = args(&mut self.given(t)?).map_err(|h| Note::of(&h))?;
        let mut m = self.given(t)?;
        let (held, digest) = digest::record(digest::EMPTY, || body(&mut m));
        held.map(|()| digest).map_err(|h| Note::of(&h))
    }

    fn property(
        &mut self,
        t: usize,
        mentions: &Mentions<P>,
        draw: fn(&mut P, &mut Draw<'_, P>) -> R<Body<P>>,
    ) -> Result<u64, Note> {
        let name = P::tests()[t].name;
        decide(self.cfg.runs, |run, seen| {
            let seed = seed_for(self.cfg.seed, name, u64::from(run));
            let mut m = self.start.machine()?;
            let mut rng = Rng::new(seed);
            let args = draw(&mut m, &mut Draw::new(&mut rng, mentions, sights::<P>(|_| {})));
            let body = args.map_err(|h| Note::of_gen(&h))?;
            let end = self.run_test(t, body, seen);
            end.map(|end| end.digest)
                .map_err(|n| Note { message: format!("{} (run {run}, seed {seed})", n.message), ..n })
        })
    }
}

/// The checks of a shard, in order, each given to `report` as it ends.
pub fn run<P: Program>(cfg: Config, shard: Shard, mut report: impl FnMut(&'static str, Verdict)) {
    let mut runner = Runner::<P> { cfg, start: Start::new(), ends: BTreeMap::new(), open: Vec::new() };
    for (_, c) in P::checks().iter().enumerate().filter(|(k, _)| shard.has(*k)) {
        let verdict = runner.check(&c.what);
        report(c.name, verdict);
    }
}
