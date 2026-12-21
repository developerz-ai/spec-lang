//! Run the checks of a program, in module order then declaration order: all
//! of them ([`run_all`]), or one declaration at a time ([`Runner`]).

use crate::counterexample::{Ended, Judged};
use crate::law::run_law;
use crate::property::run_property;
use crate::report::{CheckResult, Evidence, Kind, Report, Status};
use crate::scenario::{CaseTarget, Ctx, Ran, run_case};
use spec_lang_engine::Interp;
use spec_lang_ir::*;
use spec_lang_world::stack::with_stack;
use spec_lang_world::{Config, Digest, Stopwatch};

pub fn run_all(prog: &Program, cfg: Config) -> Report {
    with_stack(|| {
        let start = Stopwatch::start();
        let mut runner = Runner::new(prog, cfg);
        let checks = plan(prog).into_iter().flat_map(|d| runner.run(d)).map(|c| c.check).collect();
        Report { config: cfg, checks, micros: start.elapsed().as_micros() }
    })
}

/// Every declaration that has checks, in the order a report lists them.
pub fn plan(prog: &Program) -> Vec<DeclRef> {
    let mut modules: Vec<&Module> = prog.modules.iter().skip(1).collect();
    modules.sort_by(|a, b| a.name.cmp(&b.name));
    let has_checks = |d: &DeclRef| match *d {
        DeclRef::Fn(f) => !prog.func(f).cases.is_empty(),
        DeclRef::Test(_) | DeclRef::Law(_) => true,
        _ => false,
    };
    modules.into_iter().flat_map(|m| m.decls.iter().copied()).filter(has_checks).collect()
}

/// Runs one declaration at a time, on the calling thread, for a tool that
/// shows each result as it comes. A check gives the same result in any order.
pub struct Runner<'p> {
    prog: &'p Program,
    ctx: Ctx<'p>,
}

impl std::fmt::Debug for Runner<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Runner").field("cfg", &self.ctx.cfg).finish_non_exhaustive()
    }
}

impl<'p> Runner<'p> {
    pub fn new(prog: &'p Program, cfg: Config) -> Self {
        Runner { prog, ctx: Ctx::new(prog, cfg) }
    }

    /// An interpreter at the `@given` world of `t`; `None` when that world cannot be built.
    pub fn given(&mut self, t: TestId) -> Option<Interp<'p>> {
        self.ctx.given(t).ok()
    }

    /// Every check of `d`, in source order.
    pub fn run(&mut self, d: DeclRef) -> Vec<Judged> {
        match d {
            DeclRef::Fn(f) => self.cases(CaseTarget::Fn(f), &self.prog.func(f).info, &self.prog.func(f).cases),
            DeclRef::Test(t) => {
                let test = self.prog.test(t);
                if !test.cases.is_empty() {
                    self.cases(CaseTarget::Test(t), &test.info, &test.cases)
                } else if test.params.is_empty() {
                    vec![self.timed(Kind::Test, &test.info, "", Evidence::Example, |ctx| {
                        let Ran { run, record } = ctx.end_of(t);
                        let pass = || Ended::pass(record.as_ref().map(Digest::from));
                        run.failure().map_or_else(pass, |(s, d)| Ended::stopped(s, d))
                    })]
                } else {
                    let label = params_label(self.prog, &test.params);
                    let evidence = Evidence::Sampled(self.ctx.cfg.runs);
                    vec![self.timed(Kind::Property, &test.info, &label, evidence, |ctx| run_property(ctx, t))]
                }
            }
            DeclRef::Law(l) => {
                let law = self.prog.law(l);
                let label = params_label(self.prog, &law.params);
                let mut lawful = 0;
                let mut law =
                    self.timed(Kind::Law, &law.info, &label, Evidence::Example, |ctx| run_law(ctx, l, &mut lawful));
                if !law.check.blocked_by_foreign() {
                    let Config { traces, steps, .. } = self.ctx.cfg;
                    law.check.evidence = Evidence::Traces { traces, steps, lawful };
                }
                vec![law]
            }
            _ => Vec::new(),
        }
    }

    fn cases(&mut self, target: CaseTarget, info: &DeclInfo, cases: &[Case]) -> Vec<Judged> {
        let (prog, decl) = (self.prog, self.prog.qualified(info));
        let row = |(i, case): (usize, &Case)| {
            self.timed(Kind::Case, info, prog.snippet(case.span), Evidence::Example, |ctx| {
                match run_case(ctx, target, case, &decl, format!("case[{i}]")) {
                    Ok(record) => Ended::pass(record.as_ref().map(Digest::from)),
                    Err(d) if d.code == "F-BLOCKED" => Ended::stopped(Status::Blocked, d),
                    Err(d) => Ended::stopped(Status::Fail, d),
                }
            })
        };
        cases.iter().enumerate().map(row).collect()
    }

    fn timed(
        &mut self,
        kind: Kind,
        info: &DeclInfo,
        label: &str,
        evidence: Evidence,
        f: impl FnOnce(&mut Ctx<'p>) -> Ended,
    ) -> Judged {
        let start = Stopwatch::start();
        let Ended { mut status, diag, counterexample, digest } = f(&mut self.ctx);
        let mut evidence = evidence;
        // A check that reached a foreign body is blocked, whatever stage of it
        // reached the body (a case, a step, a trace, a generated run).
        if let Some(d) = diag.as_ref().filter(|d| d.code == "B-FOREIGN") {
            status = Status::Blocked;
            evidence = Evidence::Assumed(d.found.clone().unwrap_or_else(|| "foreign".to_string()));
        }
        let check = CheckResult {
            module: self.prog.module(info.module).name.clone(),
            kind,
            decl: self.prog.qualified(info),
            label: label.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" "),
            status,
            evidence,
            diag,
            digest: digest.filter(|_| self.ctx.cfg.digests),
            micros: start.elapsed().as_micros(),
        };
        Judged { check, counterexample }
    }
}

fn params_label(prog: &Program, params: &[Param]) -> String {
    let ps: Vec<String> =
        params.iter().map(|p| format!("{}: {}", p.name, spec_lang_engine::display::show_ty(prog, &p.ty))).collect();
    format!("({})", ps.join(", "))
}
