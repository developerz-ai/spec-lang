//! Scenarios and `@cases`: build the `@given` world, run the steps.

use crate::fits::Fits;
use crate::given::{Stated, twice};
use crate::pending::{Pending, Starts, pending};
use crate::plan::{Table, at_row};
use crate::reach::{Known, Marks};
use crate::watched::{Together, Watched};
use spec_lang_diag::{Diag, Severity};
use spec_lang_engine::display::{self, exact, show, show_as};
use spec_lang_engine::machine::Installed;
use spec_lang_engine::watch::{Came, Took};
use spec_lang_engine::{Env, Failure, Flow, Halt, Interp, MISSING, Value, World};
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use spec_lang_types::{Checked, TypeArg};
use spec_lang_world::choice::Picks;
use spec_lang_world::{Config, Record, Rng, seed_for};
use std::cell::OnceCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

/// How many refusals that no step shows are told of a run that failed.
const REFUSED: usize = 10;

/// The `Time` literals of the program and its constants that are a `Time`, each once, with 0. A constant that has no value
/// fails where it is read.
fn durations(base: &Interp<'_>) -> Vec<i128> {
    let prog = base.prog;
    let mut all = prog.lengths();
    all.insert(0);
    let mut it = base.aside();
    for d in prog.own() {
        if let DeclRef::Const(c) = d
            && let Ok(Value::Time(t)) = it.eval_closed(&prog.constant(c).value)
        {
            all.insert(t);
        }
    }
    all.into_iter().collect()
}

/// The operation of a test that `call` is.
fn native(prog: &Program, call: &Expr) -> Option<EngineOp> {
    let ExprKind::Call { callee: Callee::Effect(e), .. } = &call.kind else { return None };
    prog.effect_op(*e).and_then(|o| o.native)
}

/// Whether it is `clock.at(t)` or `clock.advance(d)`.
fn sets_the_clock(prog: &Program, call: &Expr) -> bool {
    matches!(native(prog, call), Some(EngineOp::ClockAt | EngineOp::ClockAdvance))
}

/// How one run of a test ended.
#[derive(Clone, Debug)]
pub(crate) enum Run {
    /// Every step held: the end world, and what the body returned, `()` without a `return`.
    Pass {
        world: World,
        value: Value,
    },
    /// A refusal nothing in the body handled. Only a `@cases` row expects
    /// one; anywhere else the run failed, for the reason given.
    Refused(Rc<Failure>, Diag),
    Fail(Diag),
    Blocked(Diag),
}

impl Run {
    /// Its diagnostic, if it has one, as `note` gives it back.
    fn noted(self, note: impl FnOnce(Diag) -> Diag) -> Run {
        match self {
            Run::Pass { .. } => self,
            Run::Refused(f, d) => Run::Refused(f, note(d)),
            Run::Fail(d) => Run::Fail(note(d)),
            Run::Blocked(d) => Run::Blocked(note(d)),
        }
    }

    /// Why it did not pass, for whoever expects no refusal.
    pub(crate) fn failure(self) -> Option<Diag> {
        match self {
            Run::Pass { .. } => None,
            Run::Refused(_, d) | Run::Fail(d) | Run::Blocked(d) => Some(d),
        }
    }
}

/// A run, and what it saw when digests were asked for: its arguments, what its steps gave and its end world.
#[derive(Clone, Debug)]
pub(crate) struct Ran {
    pub(crate) run: Run,
    pub(crate) record: Option<Record>,
    /// The evaluation steps it took from its `@given` world on.
    pub(crate) steps: u64,
    /// All that it took, that world too.
    whole: u64,
    /// The started tasks that still wait at its end, when the test does not ask about them.
    pub(crate) pending: Vec<Pending>,
}

impl Ran {
    /// A run that did not begin.
    fn none(run: Run) -> Ran {
        Ran { run, record: None, steps: 0, whole: 0, pending: Vec::new() }
    }
}

/// What the runs of one worker share: the initial world, and the end worlds
/// of tests named by `@given`.
pub(crate) struct Ctx<'p> {
    pub(crate) program: &'p Checked,
    pub(crate) prog: &'p Program,
    pub(crate) cfg: Config,
    /// An interpreter at the initial world, or why there is none, once something runs.
    base: OnceCell<Result<Interp<'p>, Diag>>,
    pub(crate) fits: Fits<'p>,
    pub(crate) marks: Marks<'p>,
    known: Result<Rc<Known>, Diag>,
    /// Each with what it came to: the check of a test that was run for a child has to know.
    end_worlds: HashMap<TestId, (Ran, Came)>,
    running: Vec<DeclRef>,
    pub(crate) watched: Watched,
    /// Whether the program draws numbers of its own, so that a run needs a seed for them.
    pub(crate) draws: bool,
    /// At the `@given` world of the law that is checked, where its traces start.
    law_start: Option<Interp<'p>>,
    /// Whether the numbers that a trace from there draws go on from there too.
    pub(crate) row_is_given: bool,
    /// How often the size of a drawn argument may be doubled ([`crate::growth`]).
    pub(crate) growth: u32,
    /// [`Self::durations`], once a trace has asked for them.
    durations: OnceCell<Vec<i128>>,
}

impl<'p> Ctx<'p> {
    pub(crate) fn new(program: &'p Checked, cfg: Config) -> Self {
        Ctx::watching(program, cfg, &Together::default())
    }

    /// One whose interpreters tell what they come to, together with those of other threads.
    pub(crate) fn watching(program: &'p Checked, cfg: Config, together: &Together) -> Self {
        let prog = &program.prog;
        let watched = together.watch();
        let (fits, marks) = (Fits::of(prog), Marks::new(program));
        let (end_worlds, running) = (HashMap::new(), Vec::new());
        let (known, draws, durations) = (Ok(Rc::default()), prog.draws(), OnceCell::new());
        let base = OnceCell::new();
        let law_start = None;
        Ctx {
            program,
            prog,
            cfg,
            base,
            fits,
            marks,
            known,
            end_worlds,
            running,
            watched,
            draws,
            law_start,
            row_is_given: false,
            growth: 0,
            durations,
        }
    }

    /// The lengths of time that the program names, and 0, ascending, in nanoseconds: a trace lets time pass by those.
    /// Evaluated for the draws alone, so the check has not come to them, and one without time does not ask.
    pub(crate) fn durations(&self) -> &[i128] {
        self.durations.get_or_init(|| self.base().as_ref().map_or_else(|_| Vec::new(), durations))
    }

    fn base(&self) -> &Result<Interp<'p>, Diag> {
        self.base.get_or_init(|| {
            // What a constant is can hang on what stands at a hole, so nobody else is told.
            let made = match &self.watched.fills {
                Some(fills) => Interp::with_fills(self.program, fills.clone()),
                None => Interp::new(self.program),
            };
            let mut base = made.map_err(|h| halt_diag(self.prog, h, None));
            base.iter_mut().for_each(|it| {
                it.watch = Some(self.watched.by.clone());
                it.runs_all = self.cfg.closures_after.is_none();
            });
            base
        })
    }

    /// What other threads need to run the check of now with this one.
    pub(crate) fn together(&self) -> Together {
        self.watched.together()
    }

    /// The same for the many runs of a check: its draws lean on what that mentions, and what they call with the same
    /// arguments is looked up.
    pub(crate) fn studied(mut self, mentions: &Mentions) -> Self {
        self.recalls();
        self.study(mentions);
        self
    }

    /// What its runs call with the same arguments is looked up from here on.
    pub(crate) fn recalls(&mut self) {
        let Some(after) = self.cfg.closures_after else { return };
        self.base();
        if let Some(Ok(base)) = self.base.get_mut() {
            base.recalls(after);
        }
    }

    /// Leans the draws from here on on what a check mentions.
    pub(crate) fn study(&mut self, mentions: &Mentions) {
        self.known = self.values_of(mentions).map(Rc::new);
    }

    /// The constants evaluated here are for the draws: a check that only draws near one has not come to it. One without a
    /// value fails where it is read, and there is nothing of it to draw. Each thread does so for itself, and no check
    /// pays for it: what one takes would hang on how many threads there are.
    fn values_of(&self, mentions: &Mentions) -> Result<Known, Diag> {
        let mut it = self.watched.by.for_nobody(|| self.interp())?;
        it.watch = None;
        let declared = mentions.consts.iter().filter(|c| self.prog.constant(**c).ty.is_some());
        let consts = declared.filter_map(|c| Some((*c, it.constant(*c).ok()?))).collect();
        Ok(Known::new(mentions.clone(), consts))
    }

    /// What the draws of the check that runs lean on; nothing before a [`Self::study`].
    pub(crate) fn known(&self) -> Result<Rc<Known>, Diag> {
        self.known.clone()
    }

    /// An interpreter at the initial world, with a full budget.
    pub(crate) fn interp(&self) -> Result<Interp<'p>, Diag> {
        match self.base() {
            Ok(base) => Ok(base.fork()),
            Err(d) => Err(d.clone()),
        }
    }

    /// Forgets the initial world and the ends of tests: the program is not what it was.
    pub(crate) fn forget(&mut self) {
        self.base = OnceCell::new();
        self.end_worlds.clear();
        self.watched.counts_anew();
        self.durations = OnceCell::new();
    }

    /// The end of a parameterless test, run once and remembered.
    pub(crate) fn end_of(&mut self, t: TestId) -> Ran {
        if let Some((r, came)) = self.end_worlds.get(&t).cloned() {
            self.watched.by.add(came);
            self.count(t);
            return r;
        }
        let watch = self.watched.by.clone();
        let (text, counts) = (self.prog.test(t).info.span, self.watched.counts(t));
        let (r, came) = watch.alone(Some(text), || {
            if counts {
                return self.run_test(t, Vec::new());
            }
            watch.for_nobody(|| self.run_test(t, Vec::new()))
        });
        watch.add(came.clone());
        self.end_worlds.insert(t, (r.clone(), came));
        r
    }

    /// Another check begins.
    pub(crate) fn begin(&mut self) {
        // What a counterexample came to that broke nothing is not this check's.
        self.watched.take();
        self.watched.counts_anew();
        self.known = Ok(Rc::default());
    }

    /// A check is counted for the tests it starts from, also where one before it has run them, and once where many threads
    /// have: what it takes hangs neither on which ran first nor on how many there are.
    fn count(&mut self, t: TestId) {
        if !self.watched.counts(t) {
            return;
        }
        if let Some(steps) = self.end_worlds.get(&t).map(|(r, _)| r.whole) {
            self.watched.by.meter.charge(Took { steps, longest: steps, rest: steps });
        }
        for g in &self.prog.test(t).given {
            if let Given::Test { test, .. } = g {
                self.count(*test);
            }
        }
    }

    /// A fresh interpreter at a test's `@given` world.
    pub(crate) fn given(&mut self, t: TestId) -> Result<Interp<'p>, Run> {
        self.start_of(DeclRef::Test(t), self.draws.then(|| self.world_seed(t, &[])))
    }

    /// A fresh interpreter at the `@given` world of a law, where each of its traces begins with a seed of its own.
    pub(crate) fn given_of_law(&mut self, l: LawId) -> Result<Interp<'p>, Run> {
        self.start_of(DeclRef::Law(l), None)
    }

    /// From here on the traces of a law start at the world of its `@given`, where `it` is. The steps that led there
    /// count now, for the law, and not for whoever is checked when nobody needs the world any more.
    pub(crate) fn start_at(&mut self, l: LawId, it: Interp<'p>) {
        self.law_start = Some(it.fork());
        self.row_is_given = self.gives_a_row(l);
    }

    /// The same for a law whose world somebody has built and judged already: nobody hears of how it is built again.
    pub(crate) fn stand_at(&mut self, l: LawId) {
        self.law_start = None;
        if self.prog.law(l).given.is_empty() {
            return;
        }
        let mut quiet = Ctx::new(self.program, self.cfg);
        self.law_start = quiet.given_of_law(l).ok();
        self.row_is_given = self.gives_a_row(l);
        for it in self.law_start.iter_mut() {
            it.watch = Some(self.watched.by.clone());
            if let Some(Ok(base)) = self.base.get() {
                it.recalls_with(base);
            }
        }
    }

    /// `random.seed(n)` in the `@given` of a law: every trace draws the row that begins there.
    fn gives_a_row(&self, l: LawId) -> bool {
        let is_seed =
            |g: &Given| matches!(g, Given::Do { call, .. } if native(self.prog, call) == Some(EngineOp::RandomSeed));
        self.prog.law(l).given.iter().any(is_seed)
    }

    /// An interpreter at the world of the `@given` of the law that is checked, with a full budget.
    pub(crate) fn at_the_given(&self) -> Result<Interp<'p>, Diag> {
        let none = || Diag::new(Severity::Error, "E-RUNTIME", "no world of a `@given` was built for this trace");
        self.law_start.as_ref().map(Interp::fork).ok_or_else(none)
    }

    /// What `@given` says of a test or a law, item by item, and nothing of any other declaration.
    fn givens(&self, d: DeclRef) -> &'p [Given] {
        match d {
            DeclRef::Test(t) => &self.prog.test(t).given,
            DeclRef::Law(l) => &self.prog.law(l).given,
            _ => &[],
        }
    }

    fn start_of(&mut self, of: DeclRef, seed: Option<u64>) -> Result<Interp<'p>, Run> {
        let decl = self.prog.qualified(self.prog.info(of));
        let mut it = self.interp().map_err(Run::Fail)?;
        self.installs(&mut it, of, &mut Vec::new()).map_err(|(d, at)| Run::Fail(d.in_decl(&decl).with_at(at)))?;
        if let Some(seed) = seed {
            it.seed(seed);
        }
        let mut stated = Stated::default();
        for (i, g) in self.givens(of).iter().enumerate() {
            let at = format!("given[{i}]");
            let refused = |span, form: &str| Run::Fail(Diag::unsupported(span, form).with_decl(decl.clone()));
            match g {
                Given::Place { place, value, span } => {
                    let clash = |d: Diag| Run::Fail(d.with_decl(decl.clone()).with_at(at.clone()));
                    let give = |it: &mut Interp<'p>| {
                        let given = it.give(place, value);
                        given.map_err(|h| {
                            Run::Fail(halt_diag(self.prog, h, Some(*span)).in_decl(&decl).with_at(at.clone()))
                        })
                    };
                    let state = match &place.root {
                        PlaceRoot::State(state) => state,
                        PlaceRoot::Device(device) => {
                            let keys = give(&mut it)?;
                            stated.register(self.prog, *device, keys, *span).map_err(clash)?;
                            continue;
                        }
                        PlaceRoot::Local { .. } => {
                            return Err(refused(place.span, "a place that is no state in `@given`"));
                        }
                    };
                    if !place.path.is_empty() {
                        let keys = give(&mut it)?;
                        it.begins_anew(*state);
                        stated.part(self.prog, *state, keys, *span).map_err(clash)?;
                        continue;
                    }
                    let v = it.eval_closed(value).map_err(|h| {
                        Run::Fail(halt_diag(self.prog, h, Some(*span)).in_decl(&decl).with_at(at.clone()))
                    })?;
                    let ty = &self.prog.state(*state).ty;
                    match it.conform(&v, ty, LabelSet::of(&self.prog.state(*state).info.labels)) {
                        Ok(None) => {
                            stated.place(self.prog, *state, *span);
                            it.world.states[state.index()] = v;
                            it.begins_anew(*state);
                        }
                        Ok(Some(reason)) => {
                            return Err(Run::Fail(
                                Diag::error(
                                    "E-CLAIM",
                                    *span,
                                    format!("this `@given` value breaks the state's type: {reason}"),
                                )
                                .with_decl(decl)
                                .with_at(at),
                            ));
                        }
                        Err(h) => return Err(Run::Fail(halt_diag(self.prog, h, Some(*span)).in_decl(&decl))),
                    }
                }
                Given::Test { test, span } => {
                    if self.running.contains(&DeclRef::Test(*test)) || DeclRef::Test(*test) == of {
                        return Err(Run::Fail(
                            Diag::error("E-TYPE-MISMATCH", *span, "`@given` tests form a cycle").with_decl(decl),
                        ));
                    }
                    if !self.prog.test(*test).params.is_empty() {
                        return Err(Run::Fail(
                            Diag::error(
                                "E-TYPE-MISMATCH",
                                *span,
                                "`@given` names a test with parameters; it has no one end world",
                            )
                            .with_decl(decl),
                        ));
                    }
                    self.running.push(of);
                    let parent = self.end_of(*test).run;
                    self.running.pop();
                    let name = self.prog.qualified(&self.prog.test(*test).info);
                    match parent {
                        Run::Pass { world, .. } => {
                            let began = self.interp().map_err(Run::Fail)?.world;
                            let joined = stated.test(self.prog, &mut it.world, world, &began, *span);
                            joined.map_err(|d| Run::Fail(d.with_decl(decl.clone())))?;
                        }
                        Run::Blocked(pd) if pd.code == "B-FOREIGN" => {
                            let mut d = Diag::new(
                                Severity::Blocked,
                                "B-FOREIGN",
                                format!("blocked by {name}, which reached a foreign body"),
                            )
                            .with_span(*span)
                            .with_decl(decl)
                            .with_at(at)
                            .with_note(pd.message.clone());
                            d.expected = pd.expected.clone();
                            d.found = pd.found.clone();
                            return Err(Run::Blocked(d));
                        }
                        Run::Refused(..) | Run::Fail(_) | Run::Blocked(_) => {
                            return Err(Run::Blocked(
                                Diag::new(Severity::Failure, "F-BLOCKED", format!("blocked by {name}"))
                                    .with_span(*span)
                                    .with_decl(decl)
                                    .with_at(at),
                            ));
                        }
                    }
                }
                Given::Do { call, span } => {
                    it.eval_closed(call).map_err(|h| {
                        Run::Fail(halt_diag(self.prog, h, Some(*span)).in_decl(&decl).with_at(at.clone()))
                    })?;
                    stated.did(sets_the_clock(self.prog, call), *span);
                }
                // Before the rest: a parent's end is reached with the parent's own.
                Given::Install { .. } => {}
            }
        }
        Ok(it)
    }

    /// The pretends of a test or a law: those of the tests it starts from, then its own in their place, each at its
    /// starting state. Two of those tests that ran one handler differently leave the choice to it. An error comes with
    /// its place in the `@given` of `of`; `path` leads from what runs to `of`.
    fn installs(&self, it: &mut Interp<'p>, of: DeclRef, path: &mut Vec<DeclRef>) -> Result<(), (Diag, String)> {
        let given = || self.givens(of).iter().enumerate().map(|(i, g)| (format!("given[{i}]"), g));
        let its_own = |h: HandlerId| {
            given()
                .any(|(_, g)| matches!(g, Given::Install { pretend, .. } if self.prog.pretend(*pretend).handler == h))
        };
        let by_default = it.machine.installed.clone();
        let mut inherited: BTreeMap<HandlerId, (Installed, Span, String)> = BTreeMap::new();
        path.push(of);
        for (at, g) in given() {
            let Given::Test { test, span } = g else { continue };
            let parent = DeclRef::Test(*test);
            if path.contains(&parent) {
                continue;
            }
            it.machine.installed.clone_from(&by_default);
            self.installs(it, parent, path).map_err(|(d, _)| (d, at.clone()))?;
            for (h, x) in it.machine.installed.iter().filter(|(h, x)| by_default.get(h) != Some(x)) {
                if let Some((_, first, _)) = inherited.get(h).filter(|(first, ..)| first != x && !its_own(*h)) {
                    let what = format!("run another pretend for `{}`", self.prog.handler(*h).info.name);
                    let d = twice(self.prog, &what, *first, *span);
                    return Err((d.with_note("name the one that runs here in this `@given`"), at));
                }
                inherited.insert(*h, (x.clone(), *span, at.clone()));
            }
        }
        path.pop();
        it.machine.installed = by_default;
        let failed = |h, span| halt_diag(self.prog, h, Some(span));
        for (x, span, at) in inherited.into_values() {
            let config = x.config.into_iter().map(Some).collect();
            it.install(x.pretend, config).map_err(|h| (failed(h, span), at))?;
        }
        for (at, g) in given() {
            if let Given::Install { pretend, args, span } = g {
                let args =
                    args.iter().map(|a| a.as_ref().map(|e| it.eval_closed(e)).transpose()).collect::<Result<_, _>>();
                let done = args.and_then(|args| it.install(*pretend, args));
                done.map_err(|h| (failed(h, *span), at))?;
            }
        }
        Ok(())
    }

    /// One run of a test from its `@given` world, its parameters bound to `args` as a call binds them.
    pub(crate) fn run_test(&mut self, t: TestId, args: Vec<Option<Value>>) -> Ran {
        match self.given(t) {
            Ok(mut it) => self.run_from(&mut it, t, args),
            Err(run) => Ran::none(run),
        }
    }

    /// [`Self::run_test`] in the world `it` is at. Only this run is on the record: `it` has none before and after.
    fn run_from(&self, it: &mut Interp<'p>, t: TestId, args: Vec<Option<Value>>) -> Ran {
        it.record = self.cfg.digests.then(Record::default);
        let left = it.steps_left();
        it.machine.picks = self.order(t, &args);
        it.machine.refused.clear();
        // A parent's world goes on drawing where it was.
        if self.draws && !args.is_empty() && !self.has_parent(t) {
            it.seed(self.world_seed(t, &args));
        }
        let mut starts = Starts { before: it.world.flight.drawn.starts, after: Vec::new() };
        let run = self.run_body(it, t, args, &mut starts).noted(|d| self.refused_unseen(it, d));
        let steps = left - it.steps_left();
        let mut record = it.record.take();
        if let Some(record) = &mut record {
            for (state, v) in self.prog.states.iter().zip(&it.world.states) {
                record.value(&self.prog.qualified(&state.info), &exact(self.prog, v));
            }
        }
        let pending = match run {
            Run::Pass { .. } | Run::Refused(..) => pending(self.prog, t, &starts, &it.world),
            Run::Fail(_) | Run::Blocked(_) => Vec::new(),
        };
        Ran { run, record, steps, whole: it.steps_taken(), pending }
    }

    /// What waits runs in an order that the seed and the arguments decide, so the same run is the same story.
    fn order(&self, t: TestId, args: &[Option<Value>]) -> Picks {
        let one_at_a_time = self.prog.rules.iter().all(|r| r.kind == RuleKind::Rule);
        if self.prog.events.is_empty() && one_at_a_time {
            return Picks::First;
        }
        Picks::Drawn(Rng::new(self.seed_of(t, args, "order")))
    }

    /// What the world of a run draws from.
    fn world_seed(&self, t: TestId, args: &[Option<Value>]) -> u64 {
        self.seed_of(t, args, "world")
    }

    fn seed_of(&self, t: TestId, args: &[Option<Value>], what: &str) -> u64 {
        let given = args.iter().map(|a| a.as_ref().map_or("_".to_string(), |v| exact(self.prog, v)));
        let given = given.collect::<Vec<_>>().join(", ");
        let name = format!("{}({given})#{what}", self.prog.qualified(&self.prog.test(t).info));
        seed_for(self.cfg.seed, &name, 0)
    }

    fn has_parent(&self, t: TestId) -> bool {
        self.prog.test(t).given.iter().any(|g| matches!(g, Given::Test { .. }))
    }

    /// `d` of a run that failed, with the deliveries that were refused in it: no step of the test shows them.
    fn refused_unseen(&self, it: &Interp<'_>, d: Diag) -> Diag {
        let refused = &it.machine.refused;
        let d = refused.iter().take(REFUSED).fold(d, |d, (e, f)| {
            let f = show(self.prog, &Value::Failure(f.clone()));
            d.with_note(format!("refused in this run, after a step: {} -> {f}", display::call(self.prog, e)))
        });
        match refused.len().saturating_sub(REFUSED) {
            0 => d,
            more => d.with_note(format!("and {more} more that were refused like these")),
        }
    }

    fn run_body(&self, it: &mut Interp<'p>, t: TestId, args: Vec<Option<Value>>, starts: &mut Starts) -> Run {
        let test = self.prog.test(t);
        let decl = self.prog.qualified(&test.info);
        let stopped = |it: &Interp<'_>, h: Halt, span, at: Option<String>, is_call: bool| {
            let place = |d: Diag| {
                let d = d.in_decl(&decl);
                at.clone().map_or(d.clone(), |at| d.with_at(at))
            };
            match h {
                Halt::Fail(f) => {
                    let what = format!("this step was refused: {}", show(self.prog, &Value::Failure(f.clone())));
                    let d = Diag::new(Severity::Failure, "F-TEST", what).with_span(span);
                    let missed = it.missed.as_ref().filter(|_| f.name == MISSING);
                    let d = match (is_call, missed) {
                        (true, _) => d.with_note(format!("write `-> fail {};` if the refusal is expected", f.name)),
                        (false, Some(_)) => d.with_note("`k in m` asks whether an entry is there"),
                        (false, None) => {
                            d.with_note(format!("only a call that is a step of its own says `-> fail {};`", f.name))
                        }
                    };
                    let d = missed.iter().fold(d, |d, missed| d.with_note(missed.says(it)));
                    let d = it.why_refused(d, &f);
                    Run::Refused(f, place(d))
                }
                Halt::Blocked(d) => Run::Blocked(place(*d)),
                h => Run::Fail(place(halt_diag(self.prog, h, Some(span)))),
            }
        };
        let mut env = match it.bind(&test.info, &test.params, args) {
            Ok(env) => env,
            Err(h) => return stopped(it, h, test.info.name_span, None, false),
        };
        if let Some(record) = &mut it.record {
            for (p, v) in test.params.iter().filter_map(|p| Some((p, env.get(p.name)?))) {
                record.value(&p.name, &exact(self.prog, v));
            }
        }
        let mut value = Value::Unit;
        for (i, s) in test.body.stmts.iter().enumerate() {
            it.missed = None;
            match it.exec(&mut env, s) {
                Ok(Flow::Normal) => {}
                Ok(Flow::Return(v)) => {
                    value = v;
                    break;
                }
                Err(h) => {
                    let is_call = matches!(&s.kind, StmtKind::Expr(e) if matches!(e.kind, ExprKind::Call { .. }));
                    return stopped(it, h, s.span, Some(format!("body.stmt[{i}]")), is_call);
                }
            }
            starts.after.push(it.world.flight.drawn.starts);
        }
        match it.check_result(&env, &test.info, &test.result, &value) {
            Ok(()) => Run::Pass { world: it.world.clone(), value },
            Err(h) => stopped(it, h, test.info.name_span, None, false),
        }
    }
}

/// A halt as a diagnostic, with `span` when the halt has none.
pub(crate) fn halt_diag(prog: &Program, h: Halt, span: Option<spec_lang_syntax::Span>) -> Diag {
    let d = match h {
        Halt::Fatal(d) | Halt::Check(d) => *d,
        Halt::Fail(f) => {
            Diag::new(Severity::Failure, "F-TEST", format!("failed with {}", show(prog, &Value::Failure(f))))
        }
        Halt::Blocked(d) => *d,
        Halt::Paused | Halt::Held(_) | Halt::Crashed | Halt::Unknown => Halt::escaped(),
    };
    match (d.span, span) {
        (None, Some(s)) => d.with_span(s),
        _ => d,
    }
}

/// Row `i` of the `@cases` of `of`: what the call, or the run of the test, gives must be what the row says. Gives what the
/// row saw.
pub(crate) fn run_case(
    ctx: &mut Ctx<'_>,
    of: Table,
    i: usize,
    decl: &str,
) -> Result<(Option<Record>, Vec<Pending>), Diag> {
    let (prog, at) = (ctx.prog, at_row(i));
    let case = &of.rows(prog)[i];
    let stopped = |h| halt_diag(prog, h, Some(case.span)).in_decl(decl).with_at(at.clone());
    // On a test the arguments are read in its `@given` world, so there is none before that world is built.
    let args = |it: &mut Interp<'_>| -> Result<Vec<_>, Diag> {
        case.args.iter().map(|a| a.as_ref().map(|e| it.eval_closed(e)).transpose().map_err(stopped)).collect()
    };
    let mut it = ctx.interp()?;
    let mut record = ctx.cfg.digests.then(Record::default);
    let mut pending = Vec::new();
    let got = match of {
        Table::Fn(f) => {
            let args = args(&mut it)?;
            // Nobody writes them, so they have no claims.
            let own: Vec<TyArg> = ctx.program.typed.row(f, i).iter().filter_map(TypeArg::written).collect();
            match it.call_fn(f, &own, args) {
                Ok(v) => Ok(v),
                Err(Halt::Fail(f)) => Err(f),
                Err(h) => return Err(stopped(h)),
            }
        }
        Table::Test(t) => {
            let ran = match ctx.given(t) {
                Ok(given) => {
                    it = given;
                    let args = args(&mut it)?;
                    ctx.run_from(&mut it, t, args)
                }
                Err(run) => Ran::none(run),
            };
            (record, pending) = (ran.record, ran.pending);
            match ran.run {
                Run::Pass { value, .. } => Ok(value),
                Run::Refused(f, _) => Err(f),
                Run::Fail(d) | Run::Blocked(d) => return Err(d.with_at(at)),
            }
        }
    };
    let (want, same) = match &case.expect {
        Expect::Value(e) => {
            let want = it.eval_closed(e).map_err(stopped)?;
            let same = matches!(&got, Ok(v) if *v == want);
            (show_as(prog, ctx.program.labels.at(e.span), &want), same)
        }
        Expect::Fail(f) => {
            let want = it.failure(&mut Env::default(), f).map_err(stopped)?;
            // A row that writes no data asks for the name only.
            let same = matches!(&got, Err(g) if g.name == want.name && (want.data.is_empty() || g.data == want.data));
            (show(prog, &Value::Failure(want)), same)
        }
    };
    if same {
        if let Some(record) = &mut record {
            record.line(&match &got {
                Ok(v) => exact(prog, v),
                Err(f) => exact(prog, &Value::Failure(f.clone())),
            });
        }
        return Ok((record, pending));
    }
    let name = match of {
        Table::Fn(f) => prog.func(f).info.name_span,
        Table::Test(t) => prog.test(t).info.name_span,
    };
    let got = match &got {
        Ok(v) => show_as(prog, ctx.program.labels.at(name), v),
        Err(f) => show(prog, &Value::Failure(f.clone())),
    };
    Err(Diag::new(Severity::Failure, "F-CASE", format!("the case gave {got}"))
        .with_span(case.span)
        .with_decl(decl)
        .with_at(at)
        .with_sides(want, got))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROGRAM: &str = include_str!("../tests/digest.slg");

    /// Runs that stop on the way, on one interpreter, then one that passes: only its own lines are on its record.
    #[test]
    fn a_run_that_stops_leaves_no_record_on_its_interpreter() {
        let program =
            Checked::typed(load_sources(vec![("m".into(), "m.slg".into(), PROGRAM.into())]).unwrap()).unwrap();
        let test = |name: &str| match program.prog.find_decl(name) {
            Ok(DeclRef::Test(t)) => t,
            other => panic!("{name} is {other:?}"),
        };
        let mut wanted = Record::default();
        ["2", "m.n = 1", "m.note = \"a\\n\""].iter().for_each(|l| wanted.line(l));
        for digests in [true, false] {
            let mut ctx = Ctx::new(&program, Config { digests, ..Config::default() });
            let mut it = ctx.given(test("m.quiet")).unwrap();
            for name in ["m.refused", "m.blocked", "m.wrong"] {
                assert!(ctx.run_from(&mut it, test(name), Vec::new()).run.failure().is_some(), "{name}");
                assert_eq!(it.record, None, "{name}");
                let ran = ctx.run_from(&mut it, test("m.quiet"), Vec::new());
                assert_eq!(ran.record, digests.then(|| wanted.clone()), "after {name}");
            }
        }
    }
}
