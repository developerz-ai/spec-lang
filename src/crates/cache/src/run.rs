//! Running the checks of a program, or not where a run could only say what an earlier one said.

use crate::open::Open;
use crate::{Cache, Key, Shelf, Trouble, key};
use spec_lang_ident::Index;
use spec_lang_testing::{Check, CheckResult, Config, Judged, Report, Runner, Seen, Status};
use spec_lang_types::Checked;
use spec_lang_wire::Object;
use spec_lang_world::Stopwatch;
use spec_lang_world::stack::with_stack;

/// Whether a run may lean on earlier ones. Without a cache every check runs and nothing is kept.
#[derive(Debug)]
pub enum Store {
    On(Cache),
    /// Passes are kept, counterexamples are not: what a run says hangs on the program and the settings alone.
    Trials(Cache),
    /// The run is asked for, not its result.
    Off,
    /// There is no place for it, and why.
    Homeless(String),
}

impl Store {
    /// The user's cache, when there is one.
    pub fn of_user() -> Store {
        Cache::of_user().map_or_else(Store::Homeless, Store::On)
    }

    /// For many programs somebody only tries, apart from the results of those that are written.
    pub fn trials(&self) -> Store {
        match self {
            Store::On(cache) | Store::Trials(cache) => Store::Trials(cache.apart("trials")),
            Store::Off | Store::Homeless(_) => Store::Off,
        }
    }

    fn state(&self) -> State {
        match self {
            Store::On(cache) | Store::Trials(cache) => State { homeless: None, trouble: cache.trouble() },
            Store::Off => State::default(),
            Store::Homeless(why) => State { homeless: Some(why.clone()), trouble: Trouble::default() },
        }
    }
}

/// What a run gave, and what it took.
#[derive(Debug)]
pub struct Tested {
    pub report: Report,
    pub cost: Cost,
    pub cache: State,
}

impl Tested {
    /// This and a later run of some of its checks as one: each result is the later one's where it has one.
    pub fn then(self, later: Tested) -> Tested {
        let mut checks = later.report.checks;
        let last = |c: CheckResult| checks.iter().position(|l| l.name == c.name).map_or(c, |at| checks.swap_remove(at));
        let all = self.report.checks.into_iter().map(last).collect();
        let report =
            Report { config: later.report.config, checks: all, micros: self.report.micros + later.report.micros };
        let cost = Cost { ran: self.cost.ran + later.cost.ran, cached: self.cost.cached + later.cost.cached };
        Tested { report, cost, cache: later.cache }
    }
}

/// How much of a report is new.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cost {
    /// Checks that were run.
    pub ran: u32,
    /// Checks whose kept pass still holds.
    pub cached: u32,
}

/// How the cache did in a run.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    /// Why nothing could be looked up or kept.
    pub homeless: Option<String>,
    pub trouble: Trouble,
}

impl State {
    /// `None` when it did what it should.
    pub fn json(&self) -> Option<Object> {
        let State { homeless, trouble: Trouble { damaged, unwritten } } = self;
        let said = Object::new()
            .set_opt("off", homeless.as_ref())
            .set_opt("damaged", (*damaged > 0).then_some(*damaged))
            .set_opt("unwritten", unwritten.as_ref());
        (!said.is_empty()).then_some(said)
    }
}

/// These checks of a program, each run or its kept pass. `index` is the program's.
pub fn run(program: &Checked, index: &Index, checks: &[Check], config: Config, store: &Store) -> Tested {
    with_stack(|| {
        let clock = Stopwatch::start();
        let mut runs = Runs::new(program, index, config, store);
        let checks = checks.iter().map(|c| runs.check(*c)).collect();
        let report = Report { config, checks, micros: clock.elapsed().as_micros() };
        Tested { report, cost: runs.cost, cache: store.state() }
    })
}

/// The checks of one program under one configuration, one at a time. A check runs where nothing is known of it.
#[derive(Debug)]
pub struct Runs<'a> {
    program: &'a Checked,
    index: &'a Index,
    config: Config,
    cache: Option<&'a Cache>,
    /// Whether what broke a check is tried again.
    tries_again: bool,
    runner: Runner<'a>,
    pub cost: Cost,
}

impl<'a> Runs<'a> {
    pub fn new(program: &'a Checked, index: &'a Index, config: Config, store: &'a Store) -> Self {
        let runner = Runner::new(program, config);
        let cache = match store {
            // A program without an initial world has no check that passes, and no check names the state that is wrong.
            Store::On(cache) | Store::Trials(cache) if runner.starts() => Some(cache),
            _ => None,
        };
        let tries_again = matches!(store, Store::On(_));
        Runs { program, index, config, cache, tries_again, runner, cost: Cost::default() }
    }

    /// The result of a check that passed when all it reads was as it is now, unless a case has been found since that it
    /// was not tried on.
    pub fn known(&self, check: Check) -> Option<CheckResult> {
        let cache = self.cache?;
        let passed = Passed::of(cache, &self.key(check))?;
        (passed.tried == self.open(cache, check).stamp()).then(|| self.report(check, &passed.seen))?
    }

    /// What is known of a check, or what it gives now, which is kept.
    pub fn check(&mut self, check: Check) -> CheckResult {
        let Some(cache) = self.cache else {
            self.cost.ran += 1;
            return self.runner.check(check).check;
        };
        let key = self.key(check);
        let open = self.open(cache, check);
        let passed = Passed::of(cache, &key).and_then(|p| Some((self.report(check, &p.seen)?, p)));
        if let Some((result, _)) = passed.as_ref().filter(|(_, p)| p.tried == open.stamp()) {
            self.cost.cached += 1;
            return result.clone();
        }
        self.cost.ran += 1;
        if let Some(result) = open.shown_as_it_was(&key, &mut self.runner, &self.config) {
            return result;
        }
        // What broke it before, then what it passed on, else a run as if nothing were known.
        let again = open.still_broken(&mut self.runner);
        let passed = passed.map(|(check, _)| Judged { check, found: None });
        let Judged { check: result, found } = again.or(passed).unwrap_or_else(|| self.runner.check(check));
        if result.status == Status::Pass {
            Passed { seen: Seen::of(&result), tried: open.stamp() }.keep(cache, &key);
        }
        if let Some(found) = found {
            open.keep(cache, &key, &result, &found);
        }
        result
    }

    /// The counterexamples to try. Trials have none: another program's would decide what they say.
    fn open(&self, cache: &Cache, check: Check) -> Open<'a> {
        if self.tries_again {
            Open::of(cache, &self.program.prog, check)
        } else {
            Open::none(&self.program.prog, check)
        }
    }

    fn report(&self, check: Check, seen: &Seen) -> Option<CheckResult> {
        seen.passed(&self.program.prog, check, &self.config)
    }

    /// The hash of all that `check` could read.
    pub fn key(&self, check: Check) -> Key {
        key(&self.program.prog, self.index, check, &self.config)
    }
}

/// A pass as it is kept.
struct Passed {
    seen: Seen,
    /// The stamp of the counterexamples it did not break on.
    tried: String,
}

impl Passed {
    fn of(cache: &Cache, key: &Key) -> Option<Passed> {
        let entry = cache.get(Shelf::Passes, key)?;
        Some(Passed { seen: Seen::read(entry.get("seen")?)?, tried: entry.get("tried")?.as_str()?.to_string() })
    }

    fn keep(&self, cache: &Cache, key: &Key) {
        cache.put(Shelf::Passes, key, Object::new().set("seen", self.seen.json()).set("tried", &self.tried));
    }
}
