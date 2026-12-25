//! Running the checks of a program, or not where a run could only say what an earlier one said.

use crate::near::Near;
use crate::open::Open;
use crate::{Cache, Key, Keys, Shelf, Trouble, replay};
use spec_lang_ident::{Hash, Index};
use spec_lang_ir::LawId;
use spec_lang_testing::{
    Allowance, Begun, Check, CheckResult, Config, Counterexample, Coverage, Found, Heard, Judged, Report, Runner, Says,
    Seen, Status, Stops, covered,
};
use spec_lang_types::Checked;
use spec_lang_wire::{Json, Object, sha256};
use spec_lang_world::Stopwatch;
use spec_lang_world::parallel::each;
use spec_lang_world::stack::with_stack;
use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::OnceLock;

/// To look up so many checks takes about as long as to begin a thread.
const LOT: usize = 16;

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

    /// What `work` gives, which hangs on nothing but `from` and this toolchain: kept, and not worked out again.
    pub fn kept(&self, from: &[&[u8]], work: impl FnOnce() -> Json) -> Json {
        self.known(from).unwrap_or_else(|| {
            let now = work();
            self.keep(from, now.clone());
            now
        })
    }

    /// What was worked out from `from` and kept.
    pub fn known(&self, from: &[&[u8]]) -> Option<Json> {
        let (cache, at) = self.place(from)?;
        cache.get(Shelf::Kept, &at)
    }

    /// Keep what was worked out from `from` and this toolchain, and hangs on nothing else.
    pub fn keep(&self, from: &[&[u8]], gives: impl Into<Json>) {
        if let Some((cache, at)) = self.place(from) {
            cache.put(Shelf::Kept, &at, gives);
        }
    }

    fn place(&self, from: &[&[u8]]) -> Option<(&Cache, Hash)> {
        let (Store::On(cache) | Store::Trials(cache)) = self else { return None };
        Some((cache, cache.own(&Hash(sha256(from)))?))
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
    /// Somebody ended the run before all checks had ended: the report has the others, and shows nothing of the program.
    pub stopped: bool,
    /// How many checks were not run, for the run ended with one that fails ([`Follow::fail_fast`]).
    pub left: usize,
}

impl Tested {
    /// A later run, with what this one took too.
    pub fn then(self, later: Tested) -> Tested {
        let cost = Cost { ran: self.cost.ran + later.cost.ran, cached: self.cost.cached + later.cost.cached };
        let report = Report { micros: self.report.micros + later.report.micros, ..later.report };
        Tested { report, cost, ..later }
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

/// Who hears of each check when it ends, and of one that is red before that where its end takes long.
pub type Hears<'h> = &'h (dyn Fn(Check, Heard<&CheckResult>) + Sync);

/// How somebody follows a run, and when it ends before every check has.
#[derive(Clone, Copy)]
pub struct Follow<'h> {
    pub hears: Hears<'h>,
    /// Where it says that nobody wants the answers any more.
    pub stops: Stops<'h>,
    /// With the first check that fails. One that a hole blocks is not finished, and no mistake.
    pub fail_fast: bool,
}

impl std::fmt::Debug for Follow<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Follow").field("fail_fast", &self.fail_fast).finish_non_exhaustive()
    }
}

impl Default for Follow<'_> {
    /// Nobody does, and every check is run.
    fn default() -> Self {
        Follow { hears: &|_, _| {}, stops: &|| false, fail_fast: false }
    }
}

/// These checks of a program, each run or its kept pass. `index` is the program's.
pub fn run(program: &Checked, index: &Index, checks: &[Check], config: Config, store: &Store) -> Tested {
    run_heard(program, index, checks, config, store, Follow::default())
}

/// [`run`], and `hears` is told of each check, in the order in which they are worth knowing.
///
/// What is red is told the moment it is known, in the order of [`Runs::each`]. What is green is told when all have ended,
/// in the order they are given, and so has the report them.
///
/// Where nobody wants the answers any more, no other run is begun and [`Tested::stopped`] says so: the report has the
/// checks that had ended. With [`Follow::fail_fast`] it has those that ended before the first that fails, and that one, and
/// [`Tested::left`] counts the others.
pub fn run_heard(
    program: &Checked,
    index: &Index,
    checks: &[Check],
    config: Config,
    store: &Store,
    Follow { hears, stops, fail_fast }: Follow<'_>,
) -> Tested {
    // The check that the run ends with.
    let last = OnceLock::new();
    let ends = || stops() || last.get().is_some();
    with_stack(|| {
        let clock = Stopwatch::start();
        let mut runs = Runs::new(program, index, config, store);
        let mut results: Vec<Option<CheckResult>> = checks.iter().map(|_| None).collect();
        runs.each(checks, &ends, &mut |at, heard| {
            let fails = !matches!(&heard, Heard::Ended(result) if result.status != Status::Fail);
            if fail_fast && fails {
                last.get_or_init(|| at);
            }
            // Another thread may have ended one meanwhile: that is kept, and is no part of the report.
            if last.get().is_some_and(|last| *last != at) {
                return;
            }
            match heard {
                Heard::Broke(broke) => hears(checks[at], Heard::Broke(broke)),
                Heard::Ended(result) => {
                    if is_red(&result) {
                        hears(checks[at], Heard::Ended(&result));
                    }
                    results[at] = Some(result);
                }
            }
        });
        let open = results.iter().filter(|r| r.is_none()).count();
        let (stopped, left) = if last.get().is_some() { (false, open) } else { (open > 0, 0) };
        let green = checks.iter().zip(&results).filter_map(|(check, r)| Some((*check, r.as_ref()?)));
        green.filter(|(_, r)| !is_red(r)).for_each(|(check, r)| hears(check, Heard::Ended(r)));
        let checks = results.into_iter().flatten().collect();
        let report = Report { config, checks, micros: clock.elapsed().as_micros() };
        Tested { report, cost: runs.cost, cache: store.state(), stopped, left }
    })
}

/// Whether there is something to do about it: a check that a `foreign` body blocks is as good as it can be here.
fn is_red(c: &CheckResult) -> bool {
    c.status != Status::Pass && !c.blocked_by_foreign()
}

/// These checks, each run, and what of the program none of them came to.
pub fn watched(program: &Checked, checks: &[Check], config: Config) -> (Tested, Coverage) {
    let (report, coverage) = covered(program, checks, config);
    let cost = Cost { ran: u32::try_from(checks.len()).unwrap_or(u32::MAX), cached: 0 };
    (Tested { report, cost, cache: State::default(), stopped: false, left: 0 }, coverage)
}

/// The checks of one program under one configuration. A check runs where nothing is known of it.
#[derive(Debug)]
pub struct Runs<'a> {
    kept: Kept<'a>,
    index: &'a Index,
    runner: Runner<'a>,
    /// What the laws that narrow the starts of a law make of them, once it was asked for. By law, and the first and the
    /// end of the traces it went on with.
    begun: BTreeMap<(LawId, u32, u32), Option<Begun>>,
    pub cost: Cost,
}

/// What is known of the checks of one program under one configuration, and where that is.
#[derive(Debug)]
struct Kept<'a> {
    program: &'a Checked,
    keys: Keys<'a>,
    config: Config,
    cache: Option<&'a Cache>,
    /// Whether what broke a check is tried again.
    tries_again: bool,
}

impl<'a> Runs<'a> {
    pub fn new(program: &'a Checked, index: &'a Index, config: Config, store: &'a Store) -> Self {
        Runs::on(program, index, config, store, Runner::new(program, config))
    }

    /// Checks that may take so many evaluation steps. One that is not green may have had too few of them.
    pub fn allowed(program: &'a Checked, index: &'a Index, config: Config, store: &'a Store, steps: Allowance) -> Self {
        Runs::on(program, index, config, store, Runner::allowed(program, config, steps))
    }

    fn on(program: &'a Checked, index: &'a Index, config: Config, store: &'a Store, runner: Runner<'a>) -> Self {
        let cache = match store {
            // A program without an initial world has no check that passes, and no check names the state that is wrong.
            Store::On(cache) | Store::Trials(cache) if runner.starts() => Some(cache),
            _ => None,
        };
        let tries_again = matches!(store, Store::On(_));
        let keys = Keys::of(&program.prog, index, &config);
        let kept = Kept { program, keys, config, cache, tries_again };
        Runs { kept, index, runner, begun: BTreeMap::new(), cost: Cost::default() }
    }

    /// The evaluation steps of the checks, also of those whose pass is known ([`Runner::steps`]).
    pub fn steps(&self) -> u64 {
        self.runner.steps()
    }

    /// Those of the longest run.
    pub fn longest(&self) -> u64 {
        self.runner.longest()
    }

    /// Whether a run came to the end of its steps, or all of them together did: then the last check says nothing.
    pub fn ran_out(&self) -> bool {
        self.runner.ran_out()
    }

    /// The result of a check that passed when all it reads was as it is now, unless a case has been found since that it
    /// was not tried on.
    pub fn known(&mut self, check: Check) -> Option<CheckResult> {
        let (cache, key) = self.kept.place(check)?;
        let passed = self.passed(cache, check, &key)?;
        self.kept.holds(cache, check, &passed)
    }

    /// Whether a kept case broke the check, of this program or of an earlier state of it.
    fn was_red(&self, check: Check) -> bool {
        self.kept.cache.is_some_and(|cache| !self.kept.open(cache, check).is_empty())
    }

    /// What is known of a check, or what it gives now, which is kept.
    pub fn check(&mut self, check: Check) -> CheckResult {
        self.tried(check, &mut |_| {}).unwrap_or_else(|| {
            self.cost.ran += 1;
            let now = self.runner.check(check);
            self.kept.keep_run(check, now)
        })
    }

    /// These checks, on the threads that the settings give. `hears` is told of each with its place, the moment it has ended,
    /// and of one that is red the moment that is known ([`Heard`]).
    ///
    /// First comes what is known to pass, then what a kept case broke: it may be mended or not. The others share the
    /// threads ([`Runner::many`]), those nearest to what was changed before the rest. Where `stops` says so no other run is
    /// begun, and nobody hears of a check that has not ended.
    pub fn each(&mut self, checks: &[Check], stops: Stops<'_>, hears: &mut dyn FnMut(usize, Heard<CheckResult>)) {
        let mut green = 0;
        let mut hears = |at: usize, heard: Heard<CheckResult>| {
            green += usize::from(matches!(&heard, Heard::Ended(result) if !is_red(result)));
            hears(at, heard);
        };
        let mut open = Vec::new();
        let plain = each(checks, LOT, |check| self.kept.known(*check));
        for ((at, check), plain) in checks.iter().enumerate().zip(plain) {
            match plain.or_else(|| self.known(*check)) {
                Some(result) => {
                    self.cost.cached += 1;
                    hears(at, Heard::Ended(result));
                }
                None => open.push(at),
            }
        }
        let prog = &self.kept.program.prog;
        let near = Near::of(prog, self.index, self.kept.cache.filter(|_| self.kept.tries_again));
        open.sort_by_cached_key(|at| near.steps(&self.kept.keys, checks[*at]));
        let (tried, mut open): (Vec<usize>, Vec<usize>) = open.into_iter().partition(|at| self.was_red(checks[*at]));
        let mut mended = Vec::new();
        for at in tried {
            let says = &mut |broke| hears(at, Heard::Broke(broke));
            match if stops() { None } else { self.tried(checks[at], says) } {
                Some(result) => hears(at, Heard::Ended(result)),
                None => mended.push(at),
            }
        }
        open.splice(..0, mended);
        let left: Vec<Check> = open.iter().map(|at| checks[*at]).collect();
        let Runs { kept, runner, cost, .. } = self;
        runner.many(&left, stops, &mut |i, heard| match heard {
            Heard::Broke(broke) => hears(open[i], Heard::Broke(broke)),
            Heard::Ended(now) => {
                cost.ran += 1;
                hears(open[i], Heard::Ended(kept.keep_run(left[i], now)));
            }
        });
        if green == spec_lang_testing::checks(prog).len() {
            near.was_green();
        }
    }

    /// What a check gives, where that takes no new run: what broke it before does so still, or it is known to pass.
    fn tried(&mut self, check: Check, says: Says<'_>) -> Option<CheckResult> {
        let (cache, key) = self.kept.place(check)?;
        let open = self.kept.open(cache, check);
        let passed = self.passed(cache, check, &key).and_then(|p| Some((self.kept.report(check, &p.seen)?, p)));
        // What the other checks may take does not hang on what is known: a pass costs what it took.
        let passed = passed.filter(|(result, _)| self.runner.count(result.took));
        if let Some((result, _)) = passed.as_ref().filter(|(_, p)| p.tried == open.stamp()) {
            self.cost.cached += 1;
            return Some(result.clone());
        }
        if let Some((mut result, found)) = open.shown_as_it_was(&key, &mut self.runner, &self.kept.config) {
            self.cost.ran += 1;
            self.kept.name(cache, check, &mut result, &found);
            return Some(result);
        }
        // What broke it before, then what it passed on.
        let (result, found) = match (open.still_broken(&mut self.runner, says), passed) {
            (Some(again), _) => (again.check, again.found),
            (None, Some((passed, _))) => (passed, None),
            (None, None) => return None,
        };
        self.cost.ran += 1;
        Some(self.kept.keep(cache, &key, check, result, found, None))
    }

    /// The kept pass of a check, by all it reads. An edit of a law is one of what each law reads whose starts it narrows,
    /// and mostly lets the same worlds in as before: then what they gave stands, which costs the drawing of the starts.
    fn passed(&mut self, cache: &Cache, check: Check, key: &Hash) -> Option<Passed> {
        if let Some(passed) = Passed::of(cache, key) {
            return Some(passed);
        }
        let Check::Law(l) = check else { return None };
        // Where the law itself is another, or what it traces, nothing is kept of it, and its starts are not drawn.
        let apart = self.kept.apart(cache, check)?;
        let more = apart.more(cache)?;
        let begun =
            self.begun.entry((l, more.start, more.end)).or_insert_with(|| self.runner.begun(l, more)).as_ref()?;
        let own = Passed::of(cache, &apart.of(&begun.says))?;
        let passed = Passed { seen: own.seen.and(begun.took), ..own };
        passed.keep(cache, key);
        Some(passed)
    }

    /// What breaks a check that is red: a kept case that does so still, else what a run comes to.
    pub fn case(&mut self, check: Check) -> Option<Counterexample> {
        let open = self.kept.cache.map(|cache| self.kept.open(cache, check));
        let kept = open.and_then(|open| open.still_broken(&mut self.runner, &mut |_| {}));
        kept.unwrap_or_else(|| self.runner.check(check)).found.map(|found| found.case)
    }

    /// The hash of all that `check` could read.
    pub fn key(&self, check: Check) -> Key {
        self.kept.keys.key(check)
    }
}

impl<'a> Kept<'a> {
    /// [`Runs::known`], where the pass was kept of all that the check reads.
    fn known(&self, check: Check) -> Option<CheckResult> {
        let (cache, key) = self.place(check)?;
        self.holds(cache, check, &Passed::of(cache, &key)?)
    }

    /// What a pass says of the check, unless a case has been found since that it was not tried on.
    fn holds(&self, cache: &Cache, check: Check, passed: &Passed) -> Option<CheckResult> {
        (passed.tried == self.open(cache, check).stamp()).then(|| self.report(check, &passed.seen))?
    }

    /// Keep what a run gave, where there is a place for it.
    fn keep_run(&self, check: Check, now: Judged) -> CheckResult {
        match self.place(check) {
            Some((cache, key)) => self.keep(cache, &key, check, now.check, now.found, Some(now.begun)),
            None => now.check,
        }
    }

    /// Keep a pass, or the case that broke the check. `begun` is of a run that began as if nothing were known.
    fn keep(
        &self,
        cache: &Cache,
        key: &Hash,
        check: Check,
        mut result: CheckResult,
        found: Option<Found>,
        begun: Option<Begun>,
    ) -> CheckResult {
        let open = self.open(cache, check);
        if result.status == Status::Pass {
            let passed = Passed { seen: Seen::of(&result), tried: open.stamp() };
            passed.keep(cache, key);
            if let (Some(apart), Some(begun)) = (self.apart(cache, check), begun) {
                cache.put(Shelf::Passes, &apart.any, vec![begun.more.start, begun.more.end]);
                Passed { seen: passed.seen.without(begun.took), ..passed }.keep(cache, &apart.of(&begun.says));
            }
        }
        if let Some(found) = found.filter(|_| self.tries_again) {
            self.name(cache, check, &mut result, &found);
            open.keep(cache, key, &result, &found);
        }
        result
    }

    /// Where a law is kept apart from those that narrow its starts, with the steps of its own runs alone. Not among
    /// trials: they may take so many steps together, and drawing the starts to look is none of them.
    fn apart(&self, cache: &Cache, check: Check) -> Option<Apart> {
        let own = self.keys.apart(check).filter(|_| self.tries_again)?;
        Some(Apart { any: cache.own(&Hash(sha256(&[b"apart", &own.0])))?, own: cache.own(&own)? })
    }

    /// Keep the case that broke a check where its handle finds it, and say the handle, or why there is none.
    fn name(&self, cache: &Cache, check: Check, result: &mut CheckResult, found: &Found) {
        let replay = replay::keep(cache, &self.program.prog, check, found);
        if let (Some(replay), Some(d)) = (replay, &mut result.diag) {
            replay::name(d, replay);
        }
    }

    /// Where the result of a check is kept.
    fn place(&self, check: Check) -> Option<(&'a Cache, Hash)> {
        let cache = self.cache?;
        Some((cache, cache.own(&self.keys.key(check))?))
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
}

/// The places of a law whose starts other laws narrow.
struct Apart {
    /// Says that a pass is kept under some starts, and which traces the law went on with in the last one. Under other
    /// starts it may go on with others: then nothing is found, for the place says all the starts.
    any: Hash,
    own: Hash,
}

impl Apart {
    /// The traces that the law went on with. `None`: no pass is kept.
    fn more(&self, cache: &Cache) -> Option<Range<u32>> {
        let kept = cache.get(Shelf::Passes, &self.any)?;
        let end = |i: usize| u32::try_from(kept.as_arr()?.get(i)?.as_int()?).ok();
        Some(end(0)?..end(1)?)
    }

    /// Where the pass is that began so.
    fn of(&self, begun: &[String]) -> Hash {
        let parts: Vec<&[u8]> =
            [b"begun".as_slice(), &self.own.0].into_iter().chain(begun.iter().map(String::as_bytes)).collect();
        Hash(sha256(&parts))
    }
}

/// A pass as it is kept.
struct Passed {
    seen: Seen,
    /// The stamp of the counterexamples it did not break on.
    tried: String,
}

impl Passed {
    fn of(cache: &Cache, key: &Hash) -> Option<Passed> {
        let entry = cache.get(Shelf::Passes, key)?;
        Some(Passed { seen: Seen::read(entry.get("seen")?)?, tried: entry.get("tried")?.as_str()?.to_string() })
    }

    fn keep(&self, cache: &Cache, key: &Hash) {
        cache.put(Shelf::Passes, key, Object::new().set("seen", self.seen.json()).set("tried", &self.tried));
    }
}
