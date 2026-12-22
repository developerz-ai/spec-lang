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

    fn state(&self) -> State {
        match self {
            Store::On(cache) => State { homeless: None, trouble: cache.trouble() },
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
    runner: Runner<'a>,
    pub cost: Cost,
}

impl<'a> Runs<'a> {
    pub fn new(program: &'a Checked, index: &'a Index, config: Config, store: &'a Store) -> Self {
        let runner = Runner::new(program, config);
        let cache = match store {
            // A program without an initial world has no check that passes, and no check names the state that is wrong.
            Store::On(cache) if runner.starts() => Some(cache),
            _ => None,
        };
        Runs { program, index, config, cache, runner, cost: Cost::default() }
    }

    /// The result of a check that passed when all it reads was as it is now.
    pub fn known(&self, check: Check) -> Option<CheckResult> {
        self.passed(check, &self.key(check))
    }

    fn passed(&self, check: Check, key: &Key) -> Option<CheckResult> {
        Seen::read(&self.cache?.get(Shelf::Passes, key)?)?.passed(&self.program.prog, check, &self.config)
    }

    /// What is known of a check, or what it gives now, which is kept. A counterexample of an earlier run is tried first.
    pub fn check(&mut self, check: Check) -> CheckResult {
        let key = self.key(check);
        if let Some(result) = self.passed(check, &key) {
            self.cost.cached += 1;
            return result;
        }
        self.cost.ran += 1;
        let Some(cache) = self.cache else { return self.runner.check(check).check };
        let program = &self.program.prog;
        let open = Open::of(cache, program, check);
        if let Some(result) = open.shown_as_it_was(&key, &mut self.runner, &self.config) {
            return result;
        }
        let Judged { check: result, found } =
            open.still_broken(&mut self.runner).unwrap_or_else(|| self.runner.check(check));
        match found {
            Some(found) => open.keep(cache, &key, &result, &found),
            None if result.status == Status::Pass => cache.put(Shelf::Passes, &key, Seen::of(&result).json()),
            None => {}
        }
        result
    }

    /// The hash of all that `check` could read.
    pub fn key(&self, check: Check) -> Key {
        key(&self.program.prog, self.index, check, &self.config)
    }
}
