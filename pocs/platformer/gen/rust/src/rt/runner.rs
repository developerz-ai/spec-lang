//! The check runner: every check of the program, with the engine's verdicts. A `@cases` row, a scenario (its `@given`
//! world, then its steps), a property (generated arguments, the lowest failing run decides) and a law (`law.rs`).

use super::program::{Body, Given, Program, What};
use super::rng::{Rng, seed_for};
use super::{Halt, R, Why, budget, digest};
use std::collections::BTreeMap;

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
        Note { code: h.code(), message: h.message() }
    }

    /// A halt while generating: a failure there is an unmet claim.
    pub(super) fn of_gen(h: &Halt) -> Self {
        match h.why() {
            Why::Fail(f) => Note::new("E-GEN", format!("a claim failed with {} while generating", f.name)),
            _ => Note::of(h),
        }
    }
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
    /// Red, unless it is a foreign body that was reached.
    fn failed(note: Note) -> Self {
        if note.code == "B-FOREIGN" { Verdict::Blocked(note) } else { Verdict::Fail(note) }
    }

    /// Why a row did not pass: one that reaches a hole is blocked by it.
    fn of_row(note: Note) -> Self {
        if note.code == "F-BLOCKED" { Verdict::Blocked(note) } else { Verdict::failed(note) }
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
    world: P::World,
    digest: u64,
}

/// Why a run of a test did not hold.
#[derive(Clone, Debug)]
enum Unmet {
    Fail(Note),
    /// It reached a hole or a foreign body, or a test it starts from did not pass.
    Blocked(Note),
}

impl Unmet {
    fn note(self) -> Note {
        match self {
            Unmet::Fail(n) | Unmet::Blocked(n) => n,
        }
    }

    fn verdict(self) -> Verdict {
        match self {
            Unmet::Fail(n) => Verdict::failed(n),
            Unmet::Blocked(n) => Verdict::Blocked(n),
        }
    }
}

type Run<P> = Result<End<P>, Unmet>;

/// The machine at the initial world, made once; every run starts from a copy of it with a full budget.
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
    fn given(&mut self, t: usize) -> Result<P, Unmet> {
        let mut m = self.start.machine().map_err(Unmet::Fail)?;
        for g in P::tests()[t].given {
            match g {
                Given::State(set) => set(&mut m).map_err(|h| Unmet::Fail(Note::of(&h)))?,
                Given::Test(parent) => m.set_world(self.parent_world(t, *parent)?),
            }
        }
        budget::refill();
        Ok(m)
    }

    /// The end world of `parent`, which test `t` starts from.
    fn parent_world(&mut self, t: usize, parent: usize) -> Result<P::World, Unmet> {
        let refused = |message: &str| Err(Unmet::Fail(Note::new("E-TYPE-MISMATCH", message)));
        if self.open.contains(&parent) || parent == t {
            return refused("`@given` tests form a cycle");
        }
        let decl = &P::tests()[parent];
        if decl.has_params {
            return refused("`@given` names a test with parameters; it has no one end world");
        }
        self.open.push(t);
        let end = self.end_of(parent);
        self.open.pop();
        match end {
            Ok(end) => Ok(end.world),
            Err(Unmet::Blocked(n)) if n.code == "B-FOREIGN" => {
                let message = format!("blocked by {}, which reached a foreign body", decl.name);
                Err(Unmet::Blocked(Note { message, ..n }))
            }
            Err(_) => Err(Unmet::Blocked(Note::new("F-BLOCKED", format!("blocked by {}", decl.name)))),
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
        match ended {
            Ok(()) => Ok(End { world: m.world().clone(), digest }),
            Err(h) => {
                let blocked = matches!(h.why(), Why::Blocked { .. });
                Err(if blocked { Unmet::Blocked(Note::of(&h)) } else { Unmet::Fail(Note::of(&h)) })
            }
        }
    }

    fn check(&mut self, what: &What<P>) -> Verdict {
        match what {
            What::Case(row) => self.case(*row).map_or_else(Verdict::of_row, |digest| Verdict::Pass { digest }),
            What::TestCase { test, args } => {
                self.test_case(*test, *args).map_or_else(Verdict::of_row, |digest| Verdict::Pass { digest })
            }
            What::Test(t) => self.end_of(*t).map_or_else(Unmet::verdict, |end| Verdict::Pass { digest: end.digest }),
            What::Property { test, draw } => self.property(*test, *draw),
            What::Law(l) => super::law::run(&self.start, self.cfg, *l)
                .map_or_else(Verdict::failed, |digest| Verdict::Pass { digest }),
        }
    }

    fn case(&self, row: fn(&mut P) -> R<()>) -> Result<u64, Note> {
        let mut m = self.start.machine()?;
        let (held, digest) = digest::record(digest::EMPTY, || row(&mut m));
        held.map(|()| digest).map_err(|h| Note::of(&h))
    }

    /// A row of a test: its arguments are evaluated on the test's `@given` world, then the test runs on another.
    fn test_case(&mut self, t: usize, args: fn(&mut P) -> R<Body<P>>) -> Result<u64, Note> {
        let body = args(&mut self.given(t).map_err(Unmet::note)?).map_err(|h| Note::of(&h))?;
        let mut m = self.given(t).map_err(Unmet::note)?;
        let (held, digest) = digest::record(digest::EMPTY, || body(&mut m));
        held.map(|()| digest).map_err(|h| Note::of(&h))
    }

    fn property(&mut self, t: usize, draw: fn(&mut P, &mut Rng) -> R<Body<P>>) -> Verdict {
        let name = P::tests()[t].name;
        let mut seen = digest::EMPTY;
        for run in 0..self.cfg.runs {
            let seed = seed_for(self.cfg.seed, name, u64::from(run));
            let drawn =
                self.start.machine().and_then(|mut m| draw(&mut m, &mut Rng::new(seed)).map_err(|h| Note::of_gen(&h)));
            let ended = drawn.map_err(Unmet::Fail).and_then(|body| self.run_test(t, body, seen));
            match ended {
                Ok(end) => seen = end.digest,
                Err(Unmet::Fail(n)) => {
                    let message = format!("{} (run {run}, seed {seed})", n.message);
                    return Unmet::Fail(Note { message, ..n }).verdict();
                }
                Err(blocked) => return blocked.verdict(),
            }
        }
        Verdict::Pass { digest: seen }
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
