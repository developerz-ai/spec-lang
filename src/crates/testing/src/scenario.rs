//! Scenarios and `@cases`: build the `@given` world, run the steps.

use crate::report::Status;
use spec_lang_diag::{Diag, Severity};
use spec_lang_engine::display::show;
use spec_lang_engine::{Failure, Flow, Halt, Interp, Value, World};
use spec_lang_ir::*;
use spec_lang_world::Config;
use std::collections::HashMap;
use std::rc::Rc;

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
    /// Why it did not pass, for whoever expects no refusal.
    pub(crate) fn failure(self) -> Option<(Status, Diag)> {
        match self {
            Run::Pass { .. } => None,
            Run::Refused(_, d) | Run::Fail(d) => Some((Status::Fail, d)),
            Run::Blocked(d) => Some((Status::Blocked, d)),
        }
    }
}

/// What the runs of one worker share: the initial world, and the end worlds
/// of tests named by `@given`.
pub(crate) struct Ctx<'p> {
    pub(crate) prog: &'p Program,
    pub(crate) cfg: Config,
    /// An interpreter at the initial world, or why there is none.
    base: Result<Interp<'p>, Diag>,
    pub(crate) shapes: Shapes,
    end_worlds: HashMap<TestId, Run>,
    running: Vec<TestId>,
}

impl<'p> Ctx<'p> {
    pub(crate) fn new(prog: &'p Program, cfg: Config) -> Self {
        let base = Interp::new(prog).map_err(|h| halt_diag(prog, h, None));
        Ctx { prog, cfg, base, shapes: Shapes::of(prog), end_worlds: HashMap::new(), running: Vec::new() }
    }

    /// An interpreter at the initial world, with a full budget.
    pub(crate) fn interp(&self) -> Result<Interp<'p>, Diag> {
        match &self.base {
            Ok(base) => Ok(base.fork()),
            Err(d) => Err(d.clone()),
        }
    }

    /// The end of a parameterless test, run once and remembered.
    pub(crate) fn end_of(&mut self, t: TestId) -> Run {
        if let Some(r) = self.end_worlds.get(&t) {
            return r.clone();
        }
        let r = self.run_test(t, Vec::new());
        self.end_worlds.insert(t, r.clone());
        r
    }

    /// A fresh interpreter at a test's `@given` world.
    pub(crate) fn given(&mut self, t: TestId) -> Result<Interp<'p>, Run> {
        let decl = self.prog.qualified(&self.prog.test(t).info);
        let mut it = self.interp().map_err(Run::Fail)?;
        for (i, g) in self.prog.test(t).given.iter().enumerate() {
            let at = format!("given[{i}]");
            match g {
                Given::State { state, value, span } => {
                    let v = it.eval_closed(value).map_err(|h| {
                        Run::Fail(halt_diag(self.prog, h, Some(*span)).in_decl(&decl).with_at(at.clone()))
                    })?;
                    let ty = &self.prog.state(*state).ty;
                    match it.conform(&v, ty) {
                        Ok(None) => it.world.states[state.index()] = v,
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
                    if self.running.contains(test) || *test == t {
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
                    self.running.push(t);
                    let parent = self.end_of(*test);
                    self.running.pop();
                    let name = self.prog.qualified(&self.prog.test(*test).info);
                    match parent {
                        Run::Pass { world, .. } => it.world = world,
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
            }
        }
        Ok(it)
    }

    /// One run of a test from its `@given` world, its parameters bound to `args` as a call binds them.
    pub(crate) fn run_test(&mut self, t: TestId, args: Vec<Option<Value>>) -> Run {
        match self.given(t) {
            Ok(mut it) => self.run_from(&mut it, t, args),
            Err(r) => r,
        }
    }

    /// [`Self::run_test`] in the world `it` is at.
    fn run_from(&self, it: &mut Interp<'p>, t: TestId, args: Vec<Option<Value>>) -> Run {
        let test = self.prog.test(t);
        let decl = self.prog.qualified(&test.info);
        let stopped = |h: Halt, span, at: Option<String>| {
            let place = |d: Diag| {
                let d = d.in_decl(&decl);
                at.clone().map_or(d.clone(), |at| d.with_at(at))
            };
            match h {
                Halt::Fail(f) => {
                    let what = format!("this step was refused: {}", show(self.prog, &Value::Failure(f.clone())));
                    let d = Diag::new(Severity::Failure, "F-TEST", what)
                        .with_span(span)
                        .with_note("write `-> fail Name;` if the refusal is expected");
                    Run::Refused(f, place(d))
                }
                Halt::Blocked(d) => Run::Blocked(place(*d)),
                h => Run::Fail(place(halt_diag(self.prog, h, Some(span)))),
            }
        };
        let mut env = match it.bind(&test.info, &test.params, args) {
            Ok(env) => env,
            Err(h) => return stopped(h, test.info.name_span, None),
        };
        let mut value = Value::Unit;
        for (i, s) in test.body.stmts.iter().enumerate() {
            match it.exec(&mut env, s) {
                Ok(Flow::Normal) => {}
                Ok(Flow::Return(v)) => {
                    value = v;
                    break;
                }
                Err(h) => return stopped(h, s.span, Some(format!("body.stmt[{i}]"))),
            }
        }
        match it.check_result(&test.info, &test.result, &value) {
            Ok(()) => Run::Pass { world: it.world.clone(), value },
            Err(h) => stopped(h, test.info.name_span, None),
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
    };
    match (d.span, span) {
        (None, Some(s)) => d.with_span(s),
        _ => d,
    }
}

/// One `@cases` row: what the call, or the run of the test, gives must be what the row says.
pub(crate) fn run_case(ctx: &mut Ctx<'_>, target: CaseTarget, case: &Case, decl: &str, at: String) -> Result<(), Diag> {
    let prog = ctx.prog;
    let stopped = |h| halt_diag(prog, h, Some(case.span)).in_decl(decl).with_at(at.clone());
    let mut it = ctx.interp()?;
    let mut args = Vec::new();
    for a in &case.args {
        args.push(a.as_ref().map(|e| it.eval_closed(e)).transpose().map_err(stopped)?);
    }
    let got = match target {
        CaseTarget::Fn(f) => match it.call_fn(f, args) {
            Ok(v) => Ok(v),
            Err(Halt::Fail(f)) => Err(f),
            Err(h) => return Err(stopped(h)),
        },
        CaseTarget::Test(t) => {
            let run = match ctx.given(t) {
                Ok(at) => {
                    it = at;
                    ctx.run_from(&mut it, t, args)
                }
                Err(r) => r,
            };
            match run {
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
            (show(prog, &want), same)
        }
        Expect::Fail(f) => {
            let data = f.args.iter().map(|e| it.eval_closed(e)).collect::<Result<Vec<_>, _>>().map_err(stopped)?;
            // A row that writes no data asks for the name only.
            let same = matches!(&got, Err(g) if g.name == f.name && (data.is_empty() || g.data == data));
            (show(prog, &Value::Failure(Rc::new(Failure { name: f.name.clone(), data }))), same)
        }
    };
    if same {
        return Ok(());
    }
    let got = match got {
        Ok(v) => show(prog, &v),
        Err(f) => show(prog, &Value::Failure(f)),
    };
    Err(Diag::new(Severity::Failure, "F-CASE", format!("the case gave {got}"))
        .with_span(case.span)
        .with_decl(decl)
        .with_at(at)
        .with_expected(want, got))
}

#[derive(Clone, Copy)]
pub(crate) enum CaseTarget {
    Fn(FnId),
    Test(TestId),
}
