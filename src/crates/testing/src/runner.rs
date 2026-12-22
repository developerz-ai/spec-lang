//! Run the checks of a program, in module order then declaration order: all
//! of them ([`run_all`]), or one declaration or check at a time ([`Runner`]).

use crate::counterexample::{Counterexample, Ended, Judged};
use crate::found::{Found, Since};
use crate::law::run_law;
use crate::plan::{Check, at_row, checks, checks_of};
use crate::property::{self, run_property};
use crate::report::{CheckResult, Evidence, Report};
use crate::scenario::{Ctx, Ran, run_case};
use spec_lang_engine::Interp;
use spec_lang_ir::*;
use spec_lang_types::Checked;
use spec_lang_world::stack::with_stack;
use spec_lang_world::{Config, Digest, Stopwatch};

pub fn run_all(program: &Checked, cfg: Config) -> Report {
    with_stack(|| {
        let start = Stopwatch::start();
        let mut runner = Runner::new(program, cfg);
        let checks = checks(&program.prog).into_iter().map(|c| runner.check(c).check).collect();
        Report { config: cfg, checks, micros: start.elapsed().as_micros() }
    })
}

/// Runs one check at a time, on the calling thread, for whoever shows each
/// result as it comes or wants only some. A check gives the same result in any order.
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
    pub fn new(program: &'p Checked, cfg: Config) -> Self {
        Runner { prog: &program.prog, ctx: Ctx::new(program, cfg) }
    }

    /// Whether the program has an initial world. Without one no check passes, whatever it reads.
    pub fn starts(&self) -> bool {
        self.ctx.interp().is_ok()
    }

    /// An interpreter at the `@given` world of `t`; `None` when that world cannot be built.
    pub fn given(&mut self, t: TestId) -> Option<Interp<'p>> {
        self.ctx.given(t).ok()
    }

    /// Every check of `d`, in source order.
    pub fn run(&mut self, d: DeclRef) -> Vec<Judged> {
        checks_of(self.prog, d).into_iter().map(|c| self.check(c)).collect()
    }

    pub fn check(&mut self, check: Check) -> Judged {
        let start = Stopwatch::start();
        let mut lawful = 0;
        let ended = self.end(check, &mut lawful);
        self.judged(check, ended, lawful, &start)
    }

    /// What `found` shows of `check`: that it is still broken, or `None`, which says nothing of other cases. It is
    /// shown as it is, or, where the program has changed since, made smaller again.
    pub fn again(&mut self, check: Check, found: Found, since: Since) -> Option<Judged> {
        let start = Stopwatch::start();
        let ended = match (check, &found.case) {
            (Check::Property(t), Counterexample::Args(_)) => property::again(&mut self.ctx, t, found, since),
            _ => None,
        };
        Some(self.judged(check, ended?, 0, &start))
    }

    fn judged(&self, check: Check, ended: Ended, lawful: u32, start: &Stopwatch) -> Judged {
        let Ended { status, diag, found, digest } = ended;
        let evidence = match diag.as_ref().filter(|d| d.code == "B-FOREIGN") {
            Some(d) => Evidence::Assumed(d.found.clone().unwrap_or_else(|| "foreign".to_string())),
            None => Evidence::of(check.kind(), &self.ctx.cfg, lawful),
        };
        let digest = digest.filter(|_| self.ctx.cfg.digests);
        let micros = start.elapsed().as_micros();
        let check = CheckResult { status, diag, digest, micros, ..CheckResult::passed(self.prog, check, evidence) };
        Judged { check, found }
    }

    fn end(&mut self, check: Check, lawful: &mut u32) -> Ended {
        let ctx = &mut self.ctx;
        match check {
            Check::Row(table, i) => {
                let decl = self.prog.qualified(self.prog.info(check.decl()));
                match run_case(ctx, table, &table.rows(self.prog)[i], &decl, at_row(i)) {
                    Ok(record) => Ended::pass(record.as_ref().map(Digest::from)),
                    Err(d) => Ended::stopped(d),
                }
            }
            Check::Test(t) => {
                let Ran { run, record, .. } = ctx.end_of(t);
                let pass = || Ended::pass(record.as_ref().map(Digest::from));
                run.failure().map_or_else(pass, Ended::stopped)
            }
            Check::Property(t) => run_property(ctx, t),
            Check::Law(l) => run_law(ctx, l, lawful),
        }
    }
}
