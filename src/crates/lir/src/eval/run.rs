//! Every check of a program, in the LIR's order, with the engine's verdicts:
//! a `@cases` row, a scenario (its `@given` world, then its steps), a
//! property (generated arguments), a law (random traces, `law.rs`).

use super::generate::{Draw, Pools, value};
use super::machine::{Env, Flow, Halt, Machine};
use super::show::show;
use super::value::{Failure, Value};
use crate::node::Expected;
use crate::program::*;
use spec_lang_diag::{Diag, Severity};
use spec_lang_ir::TestId;
use spec_lang_world::parallel::{RunResult, first_failure};
use spec_lang_world::stack::with_stack;
use spec_lang_world::{Config, Rng, seed_for};
use std::collections::BTreeMap;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Pass,
    Fail,
    Blocked,
}

impl Status {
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
    pub diag: Option<Diag>,
}

impl CheckOutcome {
    /// Blocked by a foreign body, which only a backend runs: not red.
    pub fn blocked_by_foreign(&self) -> bool {
        self.status == Status::Blocked && self.diag.as_ref().is_some_and(|d| d.code == "B-FOREIGN")
    }
}

/// Run every check.
pub fn run_all(lir: &Lir, cfg: Config) -> Vec<CheckOutcome> {
    with_stack(|| run_checks(lir, cfg))
}

fn run_checks(lir: &Lir, cfg: Config) -> Vec<CheckOutcome> {
    let mut ctx = Ctx::new(lir, cfg);
    lir.checks
        .iter()
        .map(|c| {
            let (mut status, diag) = match &c.what {
                CheckWhat::Case { target, args, expect } => match run_case(&mut ctx, *target, args, expect) {
                    Ok(()) => (Status::Pass, None),
                    Err(d) if d.code == "F-BLOCKED" => (Status::Blocked, Some(d)),
                    Err(d) => (Status::Fail, Some(d)),
                },
                CheckWhat::Test(t) => ctx.end_of(*t).failure().map_or((Status::Pass, None), |(s, d)| (s, Some(d))),
                CheckWhat::Property(t) => property(&ctx, *t),
                CheckWhat::Law(l) => super::law::run_law(&ctx, *l),
            };
            if diag.as_ref().is_some_and(|d| d.code == "B-FOREIGN") {
                status = Status::Blocked;
            }
            CheckOutcome { name: c.name.clone(), kind: c.kind, status, diag: diag.map(|d| d.in_decl(&c.decl)) }
        })
        .collect()
}

/// How one run of a test ended.
#[derive(Clone, Debug)]
pub(crate) enum Run<'l> {
    /// Every step held: the end world, and what the body returned.
    Pass {
        world: Vec<Value<'l>>,
        value: Value<'l>,
    },
    /// A refusal nothing in the body handled: what a `@cases` row may expect, and a failed run anywhere else.
    Refused(Rc<Failure<'l>>, Diag),
    Fail(Diag),
    Blocked(Diag),
}

impl Run<'_> {
    fn failure(self) -> Option<(Status, Diag)> {
        match self {
            Run::Pass { .. } => None,
            Run::Refused(_, d) | Run::Fail(d) => Some((Status::Fail, d)),
            Run::Blocked(d) => Some((Status::Blocked, d)),
        }
    }
}

/// What the runs of one worker share: the initial world, and the end worlds
/// of tests named by `@given`.
pub(crate) struct Ctx<'l> {
    pub(crate) lir: &'l Lir,
    pub(crate) cfg: Config,
    /// A machine at the initial world, or why there is none.
    base: Result<Machine<'l>, Diag>,
    end_worlds: BTreeMap<TestId, Run<'l>>,
    running: Vec<TestId>,
}

/// A halt as a diagnostic.
pub(crate) fn halt_diag(h: Halt<'_>, lir: &Lir) -> Diag {
    match h {
        Halt::Fatal(d) | Halt::Check(d) | Halt::Blocked(d) => *d,
        Halt::Fail(f) => {
            Diag::new(Severity::Failure, "F-TEST", format!("failed with {}", show(lir, &Value::Failure(f))))
        }
    }
}

impl<'l> Ctx<'l> {
    pub(crate) fn new(lir: &'l Lir, cfg: Config) -> Self {
        let base = Machine::new(lir).map_err(|h| halt_diag(h, lir));
        Ctx { lir, cfg, base, end_worlds: BTreeMap::new(), running: Vec::new() }
    }

    /// A machine at the initial world, with a full budget.
    pub(crate) fn machine(&self) -> Result<Machine<'l>, Diag> {
        match &self.base {
            Ok(base) => Ok(base.fork()),
            Err(d) => Err(d.clone()),
        }
    }

    pub(crate) fn end_of(&mut self, t: TestId) -> Run<'l> {
        if let Some(r) = self.end_worlds.get(&t) {
            return r.clone();
        }
        let r = self.run_test(t, Vec::new());
        self.end_worlds.insert(t, r.clone());
        r
    }

    /// A fresh machine at a test's `@given` world.
    fn given(&mut self, t: TestId) -> Result<Machine<'l>, Run<'l>> {
        let lir = self.lir;
        let mut m = self.machine().map_err(Run::Fail)?;
        for g in &lir.test(t).given {
            match g {
                Given::State { state, value } => {
                    let v = m.eval(&mut Env::default(), value).map_err(|h| Run::Fail(halt_diag(h, lir)))?;
                    match m.conform(&v, &lir.state(*state).check) {
                        Ok(None) => m.world[state.index()] = v,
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
                Given::Test(parent) => {
                    if self.running.contains(parent) || *parent == t {
                        return Err(Run::Fail(Diag::error(
                            "E-TYPE-MISMATCH",
                            lir.test(t).info.span,
                            "`@given` tests form a cycle",
                        )));
                    }
                    if !lir.test(*parent).params.is_empty() {
                        return Err(Run::Fail(Diag::error(
                            "E-TYPE-MISMATCH",
                            lir.test(t).info.span,
                            "`@given` names a test with parameters; it has no one end world",
                        )));
                    }
                    self.running.push(t);
                    let r = self.end_of(*parent);
                    self.running.pop();
                    let name = &lir.test(*parent).info.qualified;
                    match r {
                        Run::Pass { world, .. } => m.world = world,
                        Run::Blocked(pd) if pd.code == "B-FOREIGN" => {
                            let mut d = Diag::new(
                                Severity::Blocked,
                                "B-FOREIGN",
                                format!("blocked by {name}, which reached a foreign body"),
                            );
                            d.expected = pd.expected.clone();
                            d.found = pd.found.clone();
                            return Err(Run::Blocked(d));
                        }
                        Run::Refused(..) | Run::Fail(_) | Run::Blocked(_) => {
                            return Err(Run::Blocked(Diag::new(
                                Severity::Failure,
                                "F-BLOCKED",
                                format!("blocked by {name}"),
                            )));
                        }
                    }
                }
            }
        }
        Ok(m)
    }

    /// One run of a test from its `@given` world, its parameters bound to `args` as a call binds them.
    pub(crate) fn run_test(&mut self, t: TestId, args: Vec<Option<Value<'l>>>) -> Run<'l> {
        match self.given(t) {
            Ok(mut m) => run_from(&mut m, t, args),
            Err(r) => r,
        }
    }
}

/// [`Ctx::run_test`] in the world `m` is at.
fn run_from<'l>(m: &mut Machine<'l>, t: TestId, args: Vec<Option<Value<'l>>>) -> Run<'l> {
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
    match m.epilogue(&test.info, &test.result_check, &value) {
        Ok(()) => Run::Pass { world: m.world.clone(), value },
        Err(h) => stopped(h, test.info.span),
    }
}

/// One `@cases` row: what the call, or the run of the test, gives must be what the row says.
fn run_case<'l>(
    ctx: &mut Ctx<'l>,
    target: CaseTarget,
    args: &'l [Option<crate::node::Expr>],
    expect: &'l Expected,
) -> Result<(), Diag> {
    let lir = ctx.lir;
    let stopped = |h| halt_diag(h, lir);
    let closed = |m: &mut Machine<'l>, e: &'l crate::node::Expr| m.eval(&mut Env::default(), e).map_err(stopped);
    let mut m = ctx.machine()?;
    let mut vals = Vec::new();
    for a in args {
        vals.push(a.as_ref().map(|e| closed(&mut m, e)).transpose()?);
    }
    let got = match target {
        CaseTarget::Fn(f) => match m.call_fn(f, vals) {
            Ok(v) => Ok(v),
            Err(Halt::Fail(f)) => Err(f),
            Err(h) => return Err(stopped(h)),
        },
        CaseTarget::Test(t) => {
            let run = match ctx.given(t) {
                Ok(at) => {
                    m = at;
                    run_from(&mut m, t, vals)
                }
                Err(r) => r,
            };
            match run {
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
            (show(lir, &want), same)
        }
        Expected::Fail { name, args } => {
            let data = args.iter().map(|e| closed(&mut m, e)).collect::<Result<Vec<_>, _>>()?;
            // A row that writes no data asks for the name only.
            let same = matches!(&got, Err(g) if g.name == *name && (data.is_empty() || g.data == data));
            (show(lir, &Value::Failure(Rc::new(Failure { name: name.clone(), data }))), same)
        }
    };
    if same {
        return Ok(());
    }
    let got = match got {
        Ok(v) => show(lir, &v),
        Err(f) => show(lir, &Value::Failure(f)),
    };
    Err(Diag::new(Severity::Failure, "F-CASE", format!("the case gave {got}")).with_expected(want, got))
}

/// A property: `runs` runs, each with arguments drawn from seed
/// `seed_for(seed, decl, run)`; the first run that does not pass decides.
fn property(ctx: &Ctx<'_>, t: TestId) -> (Status, Option<Diag>) {
    let lir = ctx.lir;
    let cfg = ctx.cfg;
    let decl = &lir.test(t).info.qualified;
    let one = |ctx: &mut Ctx<'_>, run| {
        let failure = match args_of(ctx, t, decl, run) {
            Err(d) => Some((Status::Fail, d)),
            Ok(args) => ctx.run_test(t, args.into_iter().map(Some).collect()).failure().map(|(s, d)| {
                (s, d.with_note(format!("run {run}, seed {}", seed_for(cfg.seed, decl, u64::from(run)))))
            }),
        };
        RunResult { tally: 0, failure }
    };
    let merged = first_failure(cfg.runs, cfg.jobs, || Ctx::new(lir, cfg), one);
    match merged.first {
        None => (Status::Pass, None),
        Some((_, (s, d))) => (s, Some(d)),
    }
}

fn args_of<'l>(ctx: &Ctx<'l>, t: TestId, decl: &str, run: u32) -> Result<Vec<Value<'l>>, Diag> {
    let mut rng = Rng::new(seed_for(ctx.cfg.seed, decl, u64::from(run)));
    let mut m = ctx.machine()?;
    let pools = Pools::default();
    let mut out = Vec::new();
    for p in &ctx.lir.test(t).params {
        out.push(
            value(&mut m, &mut Draw::new(&mut rng, &pools), &p.check)
                .map_err(|e| e.into_diag(ctx.lir.test(t).info.span))?,
        );
    }
    Ok(out)
}
