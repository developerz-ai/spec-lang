//! Many checks on one pool of threads. What is red is wanted first, so the checks are not run one after another:
//!
//! 1. those that run once, for they take next to nothing: rows and tests;
//! 2. the first [`LOOKS`] runs of each that samples: most of what is wrong shows in one of the first;
//! 3. the rest of those runs.
//!
//! Inside of each part the order is that in which the checks are given. No thread waits for another, so a law of many
//! long traces is not what holds one core at the end while the others have nothing to do. What a check gives hangs on
//! none of this: each run is a function of its number, and they are put together by number.

use crate::counterexample::{Heard, Judged};
use crate::drawn::{Drawn, Many};
use crate::law::OverTraces;
use crate::plan::{Check, Table};
use crate::premises::text;
use crate::property::OverValues;
use crate::report::CheckResult;
use crate::runner::Runner;
use crate::scenario::Ctx;
use crate::watched::Together;
use spec_lang_diag::Diag;
use spec_lang_engine::watch::Meter;
use spec_lang_ir::{Given, Program, TestId};
use spec_lang_types::Checked;
use spec_lang_world::parallel::listen;
use spec_lang_world::{Config, Stopwatch};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::mpsc::Sender;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

/// How many runs of a check are made before the next one gets its turn.
const LOOKS: u32 = 8;

/// The parts of the work on those that sample: below which run each of them ends.
const PARTS: [u32; 2] = [LOOKS, u32::MAX];

/// Whether nobody wants the answers any more.
pub type Stops<'s> = &'s (dyn Fn() -> bool + Sync);

/// What a thread tells the one that asked.
enum Said {
    /// The check at this place ended with its only run.
    Ended(usize, Box<CheckResult>),
    /// Of the sampled check at this place every run is made that counts.
    Decided(usize),
}

/// The checks that run once and are still to be run, by their places.
struct Once {
    free: VecDeque<usize>,
    /// Tests that start from the end of another one, and those. Whoever has run a test knows its end, so one thread takes
    /// all of them, and none is run twice.
    linked: VecDeque<usize>,
    is_taken: bool,
}

impl Once {
    fn of(p: &Program, checks: &[Check]) -> Self {
        let parents = |t: &TestId| {
            let named = |g: &Given| if let Given::Test { test, .. } = g { Some(*test) } else { None };
            p.test(*t).given.iter().filter_map(named).collect::<Vec<_>>()
        };
        let all_parents: BTreeSet<TestId> =
            (0u32..).map(TestId).take(p.tests.len()).flat_map(|t| parents(&t)).collect();
        let is_linked = |at: &usize| match checks[*at] {
            Check::Row(Table::Test(t), _) | Check::Test(t) => all_parents.contains(&t) || !parents(&t).is_empty(),
            Check::Row(Table::Fn(_), _) | Check::Property(_) | Check::Law(_) => false,
        };
        let once = (0..checks.len()).filter(|at| !checks[*at].is_sampled());
        let (linked, free) = once.partition(is_linked);
        Once { free, linked, is_taken: false }
    }

    /// The next one, and whether it is linked: then whoever takes it gives the others back by [`Once::is_taken`].
    fn next(&mut self) -> Option<(usize, bool)> {
        let linked = if self.is_taken { None } else { self.linked.pop_front() };
        self.is_taken |= linked.is_some();
        linked.map(|at| (at, true)).or_else(|| Some((self.free.pop_front()?, false)))
    }
}

/// Those that run once are over at once, so each is told in its turn, whichever thread was faster.
struct Turns {
    waits: VecDeque<usize>,
    ended: BTreeMap<usize, CheckResult>,
}

impl Turns {
    fn of(checks: &[Check]) -> Self {
        Turns { waits: (0..checks.len()).filter(|at| !checks[*at].is_sampled()).collect(), ended: BTreeMap::new() }
    }

    fn ended(&mut self, at: usize, check: CheckResult, hears: &mut dyn FnMut(usize, Heard<Judged>)) {
        self.ended.insert(at, check);
        while let Some(first) = self.waits.front().copied()
            && let Some(check) = self.ended.remove(&first)
        {
            self.waits.pop_front();
            hears(first, Heard::Ended(Judged::plain(check)));
        }
    }

    /// Nothing more ends: some were never begun, for whoever asked has stopped it.
    fn end(self, hears: &mut dyn FnMut(usize, Heard<Judged>)) {
        self.ended.into_iter().for_each(|(at, check)| hears(at, Heard::Ended(Judged::plain(check))));
    }
}

/// A check that samples.
struct Sampled<'p> {
    /// Its place among those that were asked for.
    at: usize,
    check: Check,
    together: Together,
    clock: Stopwatch,
    /// Once a thread has begun with it. The error is why it has no run.
    runs: OnceLock<Result<Box<dyn Many<'p> + 'p>, Box<Diag>>>,
}

impl<'p> Sampled<'p> {
    fn begin(&self, program: &'p Checked, config: Config) -> Result<Box<dyn Many<'p> + 'p>, Box<Diag>> {
        let mut ctx = Ctx::watching(program, config, &self.together);
        Ok(match (self.check.of_values(&program.prog), self.check) {
            (None, Check::Law(l)) => {
                let asks = OverTraces::of(&mut ctx, l)?;
                Box::new(Drawn::of(&ctx, asks))
            }
            (subject, _) => {
                let subject = subject.ok_or_else(|| {
                    Box::new(Diag::unsupported(program.prog.info(self.check.decl()).span, "this check"))
                })?;
                Box::new(Drawn::of(&ctx, OverValues::of(&ctx, subject)))
            }
        })
    }

    /// Makes its next run below `end`, as [`Many::serve`] does.
    fn serve(&self, program: &'p Checked, config: Config, hand: &mut Option<Ctx<'p>>, end: u32) -> Option<bool> {
        let mut is_first = false;
        let runs = self.runs.get_or_init(|| {
            is_first = true;
            self.begin(program, config)
        });
        match runs {
            Ok(runs) => runs.serve(hand, end),
            Err(_) => is_first.then_some(true),
        }
    }
}

/// One thread's part of the work.
struct Worker<'w, 'p> {
    program: &'p Checked,
    config: Config,
    checks: &'w [Check],
    once: &'w Mutex<Once>,
    sampled: &'w [Sampled<'p>],
    /// For the checks that run once.
    own: Option<Runner<'p>>,
    /// For each that samples what it has made to run it.
    hands: Vec<Option<Ctx<'p>>>,
    /// For each part the first of those that sample which may have a run left in it. One that had none has none later, so
    /// nobody looks at it again.
    from: [usize; PARTS.len()],
}

impl Worker<'_, '_> {
    fn once(&self) -> MutexGuard<'_, Once> {
        self.once.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Makes one run. `None`: nobody has to make any more. What there is to tell of a check is with it.
    fn next(&mut self) -> Option<Option<Said>> {
        let next = self.once().next();
        if let Some((at, is_linked)) = next {
            let own = self.own.get_or_insert_with(|| Runner::new(self.program, self.config));
            let ended = own.check(self.checks[at]).check;
            if is_linked {
                self.once().is_taken = false;
            }
            return Some(Some(Said::Ended(at, Box::new(ended))));
        }
        PARTS.into_iter().zip(&mut self.from).find_map(|(end, from)| {
            while let Some((sampled, hand)) = self.sampled.get(*from).zip(self.hands.get_mut(*from)) {
                if let Some(is_decided) = sampled.serve(self.program, self.config, hand, end) {
                    return Some(is_decided.then_some(Said::Decided(*from)));
                }
                *from += 1;
            }
            None
        })
    }
}

impl<'p> Runner<'p> {
    /// Runs `checks` and tells `hears` of each when it has ended, with its place among them, and of one that is red as soon
    /// as that is known where it takes long to make small what broke it. Where `stops` says so no other run is begun, and
    /// nobody hears of a check that has not ended.
    pub fn many(&mut self, checks: &[Check], stops: Stops<'_>, hears: &mut dyn FnMut(usize, Heard<Judged>)) {
        let (program, config) = (self.ctx().program, self.ctx().cfg);
        let sampled = checks.iter().enumerate().filter(|(_, c)| c.is_sampled()).map(|(at, check)| Sampled {
            at,
            check: *check,
            together: Together::asking(text(&program.prog, *check), Meter::default()),
            clock: Stopwatch::start(),
            runs: OnceLock::new(),
        });
        let sampled: Vec<Sampled<'p>> = sampled.collect();
        let once = Mutex::new(Once::of(&program.prog, checks));
        let work = |says: Sender<Said>| {
            let hands = sampled.iter().map(|_| None).collect();
            let from = [0; PARTS.len()];
            let mut worker = Worker { program, config, checks, once: &once, sampled: &sampled, own: None, hands, from };
            while !stops()
                && let Some(said) = worker.next()
            {
                // Who asked hears until every thread has nothing more to say.
                said.into_iter().for_each(|said| drop(says.send(said)));
            }
        };
        let threads = config.jobs.min(checks.len().saturating_mul(LOOKS as usize));
        let mut turns = Turns::of(checks);
        listen(threads, work, |said| match said {
            Said::Ended(at, check) => turns.ended(at, *check, hears),
            // Nobody wants what ending it would show, and that may take long.
            Said::Decided(_) if stops() => {}
            Said::Decided(i) => {
                let Sampled { at, check, together, clock, runs } = &sampled[i];
                match runs.get() {
                    Some(Ok(runs)) => {
                        let says = &mut |broke| hears(*at, Heard::Broke(broke));
                        let ended = self.end_of(*check, &**runs, together, *clock, says);
                        hears(*at, Heard::Ended(ended));
                    }
                    Some(Err(d)) => {
                        hears(*at, Heard::Ended(self.stopped(*check, (**d).clone(), together, *clock)));
                    }
                    None => {}
                }
            }
        });
        turns.end(hears);
    }
}
