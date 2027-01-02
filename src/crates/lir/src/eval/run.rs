//! Every check of a program, in the LIR's order, with the engine's verdicts:
//! a `@cases` row, a scenario (its `@given` world, then its steps), a
//! property (generated arguments), a law (random traces, `law.rs`).

use super::asked::{Asked, Notes, text};
use super::generate::{Draw, value};
use super::machine::{Answering, Env, Flow, Halt, Halted, Machine};
use super::reach::Around;
use super::show::{exact, said, show};
use super::value::{Failure, Value};
use crate::node::Expected;
use crate::program::*;
use spec_lang_diag::{Diag, Severity};
use spec_lang_ir::{HandlerId, LawId, Mentions, TestId};
use spec_lang_syntax::Span;
use spec_lang_world::parallel::{RunResult, decide};
use spec_lang_world::stack::with_stack;
use spec_lang_world::{Config, Digest, Record, Rng, Weight, seed_for};
use std::collections::BTreeMap;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Pass,
    Fail,
    Blocked,
}

impl Status {
    /// Of a check that this diagnostic ended.
    fn of(d: &Diag) -> Status {
        if Weight::of(d.code) == Weight::Failed { Status::Fail } else { Status::Blocked }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Status::Pass => "pass",
            Status::Fail => "fail",
            Status::Blocked => "blocked",
        }
    }
}

/// One check's verdict.
#[derive(Debug)]
pub struct CheckOutcome {
    pub name: String,
    pub kind: CheckKind,
    pub status: Status,
    /// It passed and asked nothing.
    pub vacuous: bool,
    pub diag: Option<Diag>,
    /// What a passing check saw, when `Config::digests` asked for it.
    pub digest: Option<Digest>,
}

impl CheckOutcome {
    /// Blocked by a foreign body, which only a backend runs: not red.
    pub fn blocked_by_foreign(&self) -> bool {
        self.status == Status::Blocked && self.diag.as_ref().is_some_and(|d| d.code == "B-FOREIGN")
    }
}

/// Run every check.
pub fn run_all(lir: &Lir, cfg: Config) -> Vec<CheckOutcome> {
    with_stack(|| run_checks(Ctx::new(lir, cfg, None)))
}

/// The same, where a change of what a local is said to own stops when somebody else has it.
#[cfg(test)]
pub(crate) fn run_all_owning(lir: &Lir, cfg: Config) -> Vec<CheckOutcome> {
    with_stack(|| {
        let mut ctx = Ctx::new(lir, cfg, None);
        let grown = Rc::new(crate::facts::Grown::of(lir));
        ctx.base.iter_mut().for_each(|m| m.grown = Some(grown.clone()));
        run_checks(ctx)
    })
}

/// The same, where a last read takes the value out of its local.
#[cfg(test)]
pub(crate) fn run_all_taking(lir: &Lir, cfg: Config) -> Vec<CheckOutcome> {
    with_stack(|| run_checks(Ctx::new(lir, cfg, None).taking()))
}

fn run_checks(mut ctx: Ctx<'_>) -> Vec<CheckOutcome> {
    let (lir, cfg) = (ctx.lir, ctx.cfg);
    lir.checks
        .iter()
        .map(|c| {
            ctx.notes.read(text(lir, &c.what));
            let (status, diag, digest, asked) = match &c.what {
                CheckWhat::Case { target, args, expect } => match run_case(&mut ctx, *target, args, expect) {
                    Ok(record) => passed(record.as_ref().map(Digest::from), Asked::default()),
                    Err(d) => stopped(d),
                },
                CheckWhat::Test(t) => {
                    let Ran { run, record } = ctx.end_of(*t);
                    let digest = record.as_ref().map(Digest::from);
                    let asked = ctx.notes.take();
                    run.failure().map_or_else(|| passed(digest, asked), stopped)
                }
                CheckWhat::Property(t) => property(&ctx, *t),
                CheckWhat::Law(l) => super::law::run_law(&mut ctx, *l),
            };
            CheckOutcome {
                name: c.name.clone(),
                kind: c.kind,
                status,
                vacuous: status == Status::Pass && asked.nothing(lir, &c.what),
                diag: diag.map(|d| d.in_decl(&c.decl)),
                digest: digest.filter(|_| cfg.digests),
            }
        })
        .collect()
}

/// How a check ended: why it did not pass, or what it saw when digests were asked for.
pub(crate) type Ended = (Status, Option<Diag>, Option<Digest>, Asked);

pub(crate) fn passed(digest: Option<Digest>, asked: Asked) -> Ended {
    (Status::Pass, None, digest, asked)
}

pub(crate) fn stopped(d: Diag) -> Ended {
    (Status::of(&d), Some(d), None, Asked::default())
}

/// How one run of a test ended.
#[derive(Clone, Debug)]
pub(crate) enum Run<'l> {
    /// Every step held: the end world, and what the body returned.
    Pass {
        world: Vec<Value<'l>>,
        handlers: Answering<'l>,
        value: Value<'l>,
    },
    /// A refusal nothing in the body handled: what a `@cases` row may expect, and a failed run anywhere else.
    Refused(Rc<Failure<'l>>, Diag),
    Fail(Diag),
    Blocked(Diag),
}

impl Run<'_> {
    fn failure(self) -> Option<Diag> {
        match self {
            Run::Pass { .. } => None,
            Run::Refused(_, d) | Run::Fail(d) | Run::Blocked(d) => Some(d),
        }
    }
}

/// A run, and what it saw when digests were asked for: its arguments, what its steps gave and its end world.
#[derive(Clone, Debug)]
pub(crate) struct Ran<'l> {
    pub(crate) run: Run<'l>,
    pub(crate) record: Option<Record>,
}

/// What the runs of one worker share: the initial world, and the end worlds
/// of tests named by `@given`.
pub(crate) struct Ctx<'l> {
    pub(crate) lir: &'l Lir,
    pub(crate) cfg: Config,
    /// A machine at the initial world, or why there is none.
    base: Result<Machine<'l>, Diag>,
    /// Each with what it came to: the check of a test that was run for a child has to know.
    end_worlds: BTreeMap<TestId, (Ran<'l>, Asked)>,
    pub(crate) notes: Rc<Notes>,
    running: Vec<TestId>,
    /// At the `@given` world of the law that is checked, where its traces start.
    law_start: Option<Machine<'l>>,
    /// Whether a last read takes the value out of its local.
    #[cfg(test)]
    takes: bool,
}

/// A halt as a diagnostic.
pub(crate) fn halt_diag(h: Halt<'_>, lir: &Lir) -> Diag {
    match h {
        Halt::Fatal(d) | Halt::Check(d) | Halt::Blocked(d) => *d,
        Halt::Pass(end) => end.outside(),
        Halt::Open => super::machine::open(),
        Halt::Fail(f) => {
            Diag::new(Severity::Failure, "F-TEST", format!("failed with {}", show(lir, &Value::Failure(f))))
        }
    }
}

/// A machine in the world of the `@given` of a law, or why the law has no traces from there.
pub fn at_the_given(lir: &Lir, l: LawId) -> Result<Machine<'_>, Diag> {
    let mut ctx = Ctx::new(lir, Config::default(), None);
    super::law::given(&mut ctx, l)?;
    ctx.at_the_given()
}

impl<'l> Ctx<'l> {
    pub(crate) fn new(lir: &'l Lir, cfg: Config, asks: Option<Span>) -> Self {
        let notes = Rc::new(Notes::of(asks));
        let mut base = Machine::new(lir).map_err(|h| halt_diag(h, lir));
        base.iter_mut().for_each(|m| m.notes = notes.clone());
        Ctx {
            lir,
            cfg,
            base,
            end_worlds: BTreeMap::new(),
            notes,
            running: Vec::new(),
            law_start: None,
            #[cfg(test)]
            takes: false,
        }
    }

    /// Makes one like it for each thread that runs a part of the check `asks` is of.
    pub(crate) fn others(&self, asks: Option<Span>) -> impl Fn() -> Self + Sync + use<'l> {
        let (lir, cfg) = (self.lir, self.cfg);
        #[cfg(test)]
        let takes = self.takes;
        move || {
            #[cfg(test)]
            if takes {
                return Ctx::new(lir, cfg, asks).taking();
            }
            Ctx::new(lir, cfg, asks)
        }
    }

    #[cfg(test)]
    fn taking(mut self) -> Self {
        let last = Rc::new(crate::facts::LastReads::of(self.lir));
        self.base.iter_mut().for_each(|m| m.last = Some(last.clone()));
        Ctx { takes: true, ..self }
    }

    /// A machine at the initial world, with a full budget.
    pub(crate) fn machine(&self) -> Result<Machine<'l>, Diag> {
        match &self.base {
            Ok(base) => Ok(base.fork()),
            Err(d) => Err(d.clone()),
        }
    }

    pub(crate) fn end_of(&mut self, t: TestId) -> Ran<'l> {
        if let Some((r, asked)) = self.end_worlds.get(&t) {
            self.notes.add(asked.clone());
            return r.clone();
        }
        let (before, outer) = (self.notes.take(), self.notes.read(text(self.lir, &CheckWhat::Test(t))));
        let r = self.run_test(t, Vec::new());
        self.notes.read(outer);
        let asked = self.notes.take();
        self.notes.add(before);
        self.notes.add(asked.clone());
        self.end_worlds.insert(t, (r.clone(), asked));
        r
    }

    /// From here on the traces of a law start at the world of its `@given`.
    pub(crate) fn stand_at(&mut self, l: LawId) -> Result<(), Diag> {
        let law = self.lir.law(l);
        self.law_start = None;
        if !law.given.is_empty() {
            let at = self.start_of(None, &law.given, law.info.span);
            self.law_start = Some(at.map_err(|run| match run {
                Run::Fail(d) | Run::Blocked(d) | Run::Refused(_, d) => d,
                Run::Pass { .. } => Diag::unsupported(law.info.span, "this `@given`"),
            })?);
        }
        Ok(())
    }

    /// A machine at the world of the `@given` of the law that is checked, with a full budget.
    pub(crate) fn at_the_given(&self) -> Result<Machine<'l>, Diag> {
        let none = || Diag::new(Severity::Error, "E-RUNTIME", "no world of a `@given` was built for this trace");
        self.law_start.as_ref().map(Machine::fork).ok_or_else(none)
    }

    /// A fresh machine at a test's `@given` world.
    pub(super) fn given(&mut self, t: TestId) -> Result<Machine<'l>, Run<'l>> {
        let test = self.lir.test(t);
        self.start_of(Some(t), &test.given, test.info.span)
    }

    /// The world that `given` makes, written on the test `of`, or on a law; its name stands at `span`.
    fn start_of(&mut self, of: Option<TestId>, given: &'l [Given], span: Span) -> Result<Machine<'l>, Run<'l>> {
        let lir = self.lir;
        let mut m = self.machine().map_err(Run::Fail)?;
        let own = installs(&mut m, given).map_err(|h| Run::Fail(halt_diag(h, lir)))?;
        for g in given {
            match g {
                Given::Place { place, value } => {
                    let Some(state) = place.whole_state() else {
                        m.give(place, value).map_err(|h| Run::Fail(halt_diag(h, lir)))?;
                        continue;
                    };
                    let v = m.eval(&mut Env::default(), value).map_err(|h| Run::Fail(halt_diag(h, lir)))?;
                    match m.conform(&v, &lir.state(state).check, set_of(&lir.state(state).info.labels)) {
                        Ok(None) => {
                            m.world[state.index()] = v;
                            m.placed(state).map_err(|h| Run::Fail(halt_diag(h, lir)))?;
                        }
                        Ok(Some(reason)) => {
                            return Err(Run::Fail(Diag::error(
                                "E-CLAIM",
                                value.span,
                                format!("this `@given` value breaks the state's type: {reason}"),
                            )));
                        }
                        Err(h) => return Err(Run::Fail(halt_diag(h, lir))),
                    }
                }
                Given::Do(call) => {
                    m.eval(&mut Env::default(), call).map_err(|h| Run::Fail(halt_diag(h, lir)))?;
                }
                // Before the rest.
                Given::Install { .. } => {}
                Given::Test(test) => {
                    let (world, handlers) = self.parent(of, span, *test)?;
                    self.take_over(&mut m, &handlers, &own, (*test, span))?;
                    m.world = world;
                    m.around.goes_on = true;
                }
                Given::Join { test, takes, call } => {
                    let (end, handlers) = self.parent(of, span, *test)?;
                    self.take_over(&mut m, &handlers, &own, (*test, span))?;
                    let mut env = Env::default();
                    for (name, s) in takes {
                        env.push(name, end.get(s.index()).cloned().unwrap_or(Value::Unit));
                    }
                    match m.as_a_rule(&mut env, call) {
                        Ok(_) => {}
                        Err(Halt::Fail(_)) => return Err(self.differs(*test, span)),
                        Err(h) => return Err(Run::Fail(halt_diag(h, lir))),
                    }
                }
            }
        }
        Ok(m)
    }

    /// What the handlers were told in the test `of` goes on, but for those of the pretends that the `@given` names.
    fn take_over(
        &self,
        m: &mut Machine<'l>,
        end: &Answering<'l>,
        own: &[HandlerId],
        (of, span): (TestId, Span),
    ) -> Result<(), Run<'l>> {
        let began = self.machine().map_err(Run::Fail)?.answering();
        if m.take_over(end, &began, own) { Ok(()) } else { Err(self.differs(of, span)) }
    }

    fn differs(&self, test: TestId, span: Span) -> Run<'l> {
        let name = &self.lir.test(test).info.qualified;
        let what = format!("`{name}` and an item of the `@given` before it leave different worlds");
        Run::Fail(Diag::error("E-WORLD", span, what))
    }

    /// The end of a test that a `@given` names: that of the test `of`, or of a law.
    fn parent(&mut self, of: Option<TestId>, span: Span, parent: TestId) -> Result<End<'l>, Run<'l>> {
        let lir = self.lir;
        let wrong = |what: &str| Err(Run::Fail(Diag::error("E-TYPE-MISMATCH", span, what)));
        if self.running.contains(&parent) || Some(parent) == of {
            return wrong("`@given` tests form a cycle");
        }
        if !lir.test(parent).params.is_empty() {
            return wrong("`@given` names a test with parameters; it has no one end world");
        }
        self.running.extend(of);
        let r = self.end_of(parent).run;
        self.running.truncate(self.running.len() - usize::from(of.is_some()));
        let name = &lir.test(parent).info.qualified;
        match r {
            Run::Pass { world, handlers, .. } => Ok((world, handlers)),
            Run::Blocked(pd) if pd.code == "B-FOREIGN" => {
                let what = format!("blocked by {name}, which reached a foreign body");
                let mut d = Diag::new(Severity::Blocked, "B-FOREIGN", what);
                d.expected.clone_from(&pd.expected);
                d.found.clone_from(&pd.found);
                Err(Run::Blocked(d))
            }
            Run::Refused(..) | Run::Fail(_) | Run::Blocked(_) => {
                Err(Run::Blocked(Diag::new(Severity::Failure, "F-BLOCKED", format!("blocked by {name}"))))
            }
        }
    }

    /// One run of a test from its `@given` world, its parameters bound to `args` as a call binds them.
    pub(crate) fn run_test(&mut self, t: TestId, args: Vec<Option<Value<'l>>>) -> Ran<'l> {
        match self.given(t) {
            Ok(mut m) => run_from(&mut m, t, args, self.cfg),
            Err(run) => Ran { run, record: None },
        }
    }
}

/// The states and the handlers of a world in which a test ended.
type End<'l> = (Vec<Value<'l>>, Answering<'l>);

/// The pretends that a `@given` names, each at its starting state. Gives their handlers.
fn installs<'l>(m: &mut Machine<'l>, given: &'l [Given]) -> Halted<'l, Vec<HandlerId>> {
    let mut own = Vec::new();
    for g in given {
        let Given::Install { pretend, args } = g else { continue };
        let told = args.iter().map(|a| a.as_ref().map(|e| m.eval(&mut Env::default(), e)).transpose());
        let told = told.collect::<Result<_, _>>()?;
        m.install(*pretend, told)?;
        own.push(m.lir.pretends[pretend.index()].handler);
    }
    Ok(own)
}

/// [`Ctx::run_test`] in the world `m` is at. Only this run is on the record: `m` has none before and after.
pub(super) fn run_from<'l>(m: &mut Machine<'l>, t: TestId, args: Vec<Option<Value<'l>>>, cfg: Config) -> Ran<'l> {
    if m.kernel().is_some() {
        let shown = args.iter().map(|a| a.as_ref().map_or("_".into(), |v| exact(m.lir, v)));
        let run = format!("{}({})", m.lir.test(t).info.qualified, shown.collect::<Vec<_>>().join(", "));
        m.seed(seed_for(cfg.seed, &format!("{run}#world"), 0));
        m.around.order = Some(Rng::new(seed_for(cfg.seed, &format!("{run}#order"), 0)));
    }
    m.record = cfg.digests.then(Record::default);
    let run = run_body(m, t, args);
    let mut record = m.record.take();
    if let Some(record) = &mut record {
        world(m.lir, &m.world, record);
    }
    Ran { run, record }
}

/// The states of a world that a program can see: a kernel's are no part of it.
pub(crate) fn seen<'l>(lir: &Lir, states: &[Value<'l>]) -> Vec<Value<'l>> {
    let of = |(state, v): (&State, &Value<'l>)| if state.role == StateRole::Kernel { Value::Unit } else { v.clone() };
    lir.states.iter().zip(states).map(of).collect()
}

/// A world as a record has it: every state of the program, in the LIR's order.
pub(crate) fn world(lir: &Lir, states: &[Value<'_>], record: &mut Record) {
    for (state, v) in lir.states.iter().zip(states).filter(|(s, _)| s.role == StateRole::Program) {
        record.value(&state.info.qualified, &exact(lir, v));
    }
}

fn run_body<'l>(m: &mut Machine<'l>, t: TestId, args: Vec<Option<Value<'l>>>) -> Run<'l> {
    let lir = m.lir;
    let test = lir.test(t);
    let stopped = |h, span| match h {
        Halt::Blocked(d) => Run::Blocked(*d),
        Halt::Fail(f) => {
            let what = format!("this step was refused: {}", show(lir, &Value::Failure(f.clone())));
            Run::Refused(f, Diag::new(Severity::Failure, "F-TEST", what).with_span(span))
        }
        h => Run::Fail(halt_diag(h, lir)),
    };
    let mut env = match m.prologue(&test.info, &test.params, args) {
        Ok(env) => env,
        Err(h) => return stopped(h, test.info.span),
    };
    if let Some(record) = &mut m.record {
        for (p, v) in test.params.iter().filter_map(|p| Some((p, env.get(&p.name)?))) {
            record.value(&p.name, &exact(lir, v));
        }
    }
    let mut value = Value::Unit;
    for s in &test.body.stmts {
        match m.exec(&mut env, s) {
            Ok(Flow::Normal) => {}
            Ok(Flow::Return(v)) => {
                value = v;
                break;
            }
            Err(h) => return stopped(h, s.span),
        }
    }
    match m.epilogue(&test.info, &test.result_check, false, &value) {
        Ok(()) => Run::Pass { world: m.world.clone(), handlers: m.answering(), value },
        Err(h) => stopped(h, test.info.span),
    }
}

/// One `@cases` row: what the call, or the run of the test, gives must be what the row says. Gives what the row saw.
fn run_case<'l>(
    ctx: &mut Ctx<'l>,
    target: CaseTarget,
    args: &'l [Option<crate::node::Expr>],
    expect: &'l Expected,
) -> Result<Option<Record>, Diag> {
    let lir = ctx.lir;
    let stopped = |h| halt_diag(h, lir);
    let closed = |m: &mut Machine<'l>, e: &'l crate::node::Expr| m.eval(&mut Env::default(), e).map_err(stopped);
    // On a test the arguments are read in its `@given` world, so there is none before that world is built.
    let args = |m: &mut Machine<'l>| -> Result<Vec<_>, Diag> {
        args.iter().map(|a| a.as_ref().map(|e| closed(m, e)).transpose()).collect()
    };
    let mut m = ctx.machine()?;
    let mut record = ctx.cfg.digests.then(Record::default);
    let got = match target {
        CaseTarget::Fn(f) => {
            let args = args(&mut m)?;
            match m.call_fn(f, args) {
                Ok(v) => Ok(v),
                Err(Halt::Fail(f)) => Err(f),
                Err(h) => return Err(stopped(h)),
            }
        }
        CaseTarget::Test(t) => {
            let ran = match ctx.given(t) {
                Ok(given) => {
                    m = given;
                    let args = args(&mut m)?;
                    run_from(&mut m, t, args, ctx.cfg)
                }
                Err(run) => Ran { run, record: None },
            };
            record = ran.record;
            match ran.run {
                Run::Pass { value, .. } => Ok(value),
                Run::Refused(f, _) => Err(f),
                Run::Fail(d) | Run::Blocked(d) => return Err(d),
            }
        }
    };
    let (want, same) = match expect {
        Expected::Value(e) => {
            let want = closed(&mut m, e)?;
            let same = matches!(&got, Ok(v) if *v == want);
            (said(lir, lir.labels.at(e.span), &want), same)
        }
        Expected::Fail { name, args } => {
            let data = args.iter().map(|e| closed(&mut m, e)).collect::<Result<Vec<_>, _>>()?;
            // A row that writes no data asks for the name only.
            let same = matches!(&got, Err(g) if g.name == *name && (data.is_empty() || g.data == data));
            (show(lir, &Value::Failure(Rc::new(Failure { name: name.clone(), data }))), same)
        }
    };
    if same {
        if let Some(record) = &mut record {
            record.line(&match &got {
                Ok(v) => exact(lir, v),
                Err(f) => exact(lir, &Value::Failure(f.clone())),
            });
        }
        return Ok(record);
    }
    let info = match target {
        CaseTarget::Fn(f) => &lir.func(f).info,
        CaseTarget::Test(t) => &lir.test(t).info,
    };
    let got = match &got {
        Ok(v) => said(lir, set_of(&info.labels), v),
        Err(f) => show(lir, &Value::Failure(f.clone())),
    };
    Err(Diag::new(Severity::Failure, "F-CASE", format!("the case gave {got}")).with_sides(want, got))
}

/// A property: `runs` runs, each with arguments drawn from seed
/// `seed_for(seed, decl, run)`; the heaviest run that does not pass decides, then the lowest.
fn property(ctx: &Ctx<'_>, t: TestId) -> Ended {
    let lir = ctx.lir;
    let cfg = ctx.cfg;
    let decl = &lir.test(t).info.qualified;
    let one = |ctx: &mut Ctx<'_>, run| {
        let test = ctx.lir.test(t);
        let (failure, record) = match args_of(ctx, &test.info, &test.params, &test.mentions, run) {
            Err(d) => (Some(d), None),
            Ok(args) => {
                let ran = ctx.run_test(t, args.into_iter().map(Some).collect());
                let note = || format!("run {run}, seed {}", seed_for(cfg.seed, decl, u64::from(run)));
                (ran.run.failure().map(|d| d.with_note(note())), ran.record)
            }
        };
        RunResult { tally: ctx.notes.take(), failure, record }
    };
    let start = ctx.others(text(lir, &CheckWhat::Property(t)));
    let merged = decide(cfg.runs, cfg.jobs, |d: &Diag| Weight::of(d.code), start, one);
    match merged.first {
        None => passed(merged.digest, merged.tally),
        Some((_, d)) => stopped(d),
    }
}

/// The values of run number `run` of the property or the law `info`.
pub(crate) fn args_of<'l>(
    ctx: &Ctx<'l>,
    info: &Info,
    params: &'l [Param],
    mentions: &'l Mentions,
    run: u32,
) -> Result<Vec<Value<'l>>, Diag> {
    let mut rng = Rng::new(seed_for(ctx.cfg.seed, &info.qualified, u64::from(run)));
    let mut m = ctx.machine()?;
    let mut draw = Draw::new(&mut rng, Around::default(), mentions);
    params.iter().map(|p| value(&mut m, &mut draw, &p.labels, &p.check).map_err(|e| e.into_diag(info.span))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use spec_lang_types::Checked;

    const PROGRAM: &str = include_str!("../../../testing/tests/digest.slg");

    /// Runs that stop on the way, on one machine, then one that passes: only its own lines are on its record.
    #[test]
    fn a_run_that_stops_leaves_no_record_on_its_machine() {
        let prog = spec_lang_ir::load_sources(vec![("m".into(), "m.slg".into(), PROGRAM.into())]).unwrap();
        let lir = crate::lower(&Checked::typed(prog).unwrap()).unwrap();
        let test =
            |name: &str| TestId(u32::try_from(lir.tests.iter().position(|t| t.info.name == name).unwrap()).unwrap());
        let mut wanted = Record::default();
        ["2", "m.n = 1", "m.note = \"a\\n\""].iter().for_each(|l| wanted.line(l));
        for digests in [true, false] {
            let cfg = Config { digests, ..Config::default() };
            let mut m = Ctx::new(&lir, cfg, None).machine().unwrap();
            for name in ["refused", "blocked", "wrong"] {
                assert!(run_from(&mut m, test(name), Vec::new(), cfg).run.failure().is_some(), "{name}");
                assert_eq!(m.record, None, "{name}");
                let ran = run_from(&mut m, test("quiet"), Vec::new(), cfg);
                assert_eq!(ran.record, digests.then(|| wanted.clone()), "after {name}");
            }
        }
    }
}
