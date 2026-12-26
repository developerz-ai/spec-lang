//! Run the checks of a program, in module order then declaration order: all
//! of them ([`run_all`]), or one declaration or check at a time ([`Runner`]).

use crate::counterexample::{BrokenTrace, Counterexample, Ended, Judged, Says};
use crate::drawn::Many;
use crate::found::{Found, Since};
use crate::law::{self, run_law};
use crate::plan::{Check, checks, checks_of};
use crate::premises::{Asked, text};
use crate::property::{self, run_property};
use crate::report::{Begun, CheckResult, Evidence, Report, Status, Traces};
use crate::scenario::{Ctx, Ran, run_case};
use crate::trace::Start;
use crate::watched::Together;
use spec_lang_diag::Diag;
use spec_lang_engine::Interp;
use spec_lang_engine::fill::{Fills, Reached};
use spec_lang_engine::watch::{Allowance, Came, Meter, Took};
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use spec_lang_types::Checked;
use spec_lang_world::stack::with_stack;
use spec_lang_world::{Config, Digest, Stopwatch};
use std::ops::Range;
use std::sync::Arc;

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

    pub(crate) fn ctx(&self) -> &Ctx<'p> {
        &self.ctx
    }

    /// One that also says which way every choice went that a check came to ([`Judged::came`]), not only the premises of
    /// the laws.
    pub fn watching(program: &'p Checked, cfg: Config) -> Self {
        Runner { prog: &program.prog, ctx: Ctx::watching(program, cfg, &Together::of(true, Meter::default())) }
    }

    /// One whose checks may take so many evaluation steps. A run that comes to the end of them stops with `E-RUNTIME`:
    /// a check that passes had enough of them, one that does not may be right.
    pub fn allowed(program: &'p Checked, cfg: Config, steps: Allowance) -> Self {
        Runner { prog: &program.prog, ctx: Ctx::watching(program, cfg, &Together::of(false, Meter::of(steps))) }
    }

    /// [`Runner::allowed`], and [`Runner::watching`].
    pub fn tracing(program: &'p Checked, cfg: Config, steps: Allowance) -> Self {
        Runner { prog: &program.prog, ctx: Ctx::watching(program, cfg, &Together::of(true, Meter::of(steps))) }
    }

    /// [`Runner::allowed`], where `fills` stand at the holes of the program. Whoever puts another expression there says so
    /// ([`Runner::refilled`]).
    pub fn filled(program: &'p Checked, cfg: Config, steps: Allowance, fills: Arc<Fills>, hole: (Span, usize)) -> Self {
        let together = Together::filled(Meter::of(steps), fills, hole);
        Runner { prog: &program.prog, ctx: Ctx::watching(program, cfg, &together) }
    }

    /// Where the runs were that came to the hole since somebody last asked, up to so many.
    pub fn reached(&self) -> Vec<Reached> {
        self.ctx.watched.by.reached()
    }

    /// Something else stands at the holes than before: what is known of runs is known no more.
    pub fn refilled(&mut self) {
        self.ctx.forget();
    }

    /// One that draws larger arguments than `test` does, of a check and of the calls of a trace: every text, list and
    /// whole number may be doubled up to so many times.
    pub fn growing(mut self, times: u32) -> Self {
        self.ctx.growth = times;
        self
    }

    /// Take a pass that is known, which took so much, instead of the check: what the others may take is the same. `false`
    /// when a run would have come to the end of what is allowed.
    pub fn count(&self, took: Took) -> bool {
        let meter = &self.ctx.watched.by.meter;
        let allowed = meter.allows(took);
        if allowed {
            meter.charge(took);
        }
        allowed
    }

    /// The evaluation steps the checks have taken, those of runs that made a counterexample smaller too. Of checks that
    /// did not pass the number depends on `jobs`.
    pub fn steps(&self) -> u64 {
        self.ctx.watched.by.meter.spent()
    }

    /// Those of the longest run.
    pub fn longest(&self) -> u64 {
        self.ctx.watched.by.meter.most()
    }

    /// Whether a run came to the end of its steps, or all of them together did.
    pub fn ran_out(&self) -> bool {
        self.ctx.watched.by.meter.ran_out()
    }

    /// Whether the program has an initial world. Without one no check passes, whatever it reads.
    pub fn starts(&self) -> bool {
        Interp::starts(self.ctx.program)
    }

    /// An interpreter at the `@given` world of `t`; `None` when that world cannot be built.
    pub fn given(&mut self, t: TestId) -> Option<Interp<'p>> {
        self.ctx.given(t).ok()
    }

    /// An interpreter where the trace `t` of `l` begins, or the calls that lead to its start; `None` when that world
    /// cannot be built.
    pub fn starts_at(&mut self, l: LawId, t: &BrokenTrace) -> Option<Interp<'p>> {
        self.ctx.stand_at(l);
        let mut it = if let Start::Given = t.start { self.ctx.at_the_given() } else { self.ctx.interp() }.ok()?;
        if let Start::Drawn(w) = &t.start {
            it.world = w.clone();
        }
        Some(it)
    }

    /// Every check of `d`, in source order.
    pub fn run(&mut self, d: DeclRef) -> Vec<Judged> {
        checks_of(self.prog, d).into_iter().map(|c| self.check(c)).collect()
    }

    pub fn check(&mut self, check: Check) -> Judged {
        let start = Stopwatch::start();
        self.ctx.begin();
        self.ctx.watched.by.reads(Some(text(self.prog, check)));
        let mut traces = Traces::default();
        let meter = self.ctx.watched.by.meter.clone();
        let (ended, took) = meter.during(|| self.end(check, &mut traces));
        let came = self.ctx.watched.take();
        self.judged(check, ended, traces, came, took, &start)
    }

    /// How a check ends whose `runs` others have made.
    pub(crate) fn end_of(
        &mut self,
        check: Check,
        runs: &dyn Many<'p>,
        by: &Together,
        clock: Stopwatch,
        says: Says<'_>,
    ) -> Judged {
        self.ctx.begin();
        self.ctx.watched.by.reads(Some(text(self.prog, check)));
        let mut traces = Traces::default();
        let ended = runs.end(&mut self.ctx, &mut traces, says);
        self.judged(check, ended, traces, by.take(), by.took(), &clock)
    }

    /// The same of one that `d` keeps from being run.
    pub(crate) fn stopped(&self, check: Check, d: Diag, by: &Together, clock: Stopwatch) -> Judged {
        self.judged(check, Ended::stopped(d), Traces::default(), by.take(), by.took(), &clock)
    }

    /// What `found` shows of `check`: that it is still broken, or `None`, which says nothing of other cases. It is
    /// shown as it is, or, where the program has changed since, made smaller again.
    pub fn again(&mut self, check: Check, found: Found, since: Since) -> Option<Judged> {
        self.again_heard(check, found, since, &mut |_| {})
    }

    /// [`Runner::again`], and `says` hears that the check is red before the case is made smaller, where that takes long.
    pub fn again_heard(&mut self, check: Check, found: Found, since: Since, says: Says<'_>) -> Option<Judged> {
        let start = Stopwatch::start();
        self.ctx.begin();
        self.ctx.watched.by.reads(Some(text(self.prog, check)));
        let (ended, traces) = match (check.of_values(self.prog), check) {
            (Some(subject), _) => (property::again(&mut self.ctx, subject, found, since, says)?, Traces::default()),
            (None, Check::Law(l)) => law::again(&mut self.ctx, l, found, since, says)?,
            (None, _) => return None,
        };
        let came = self.ctx.watched.take();
        Some(self.judged(check, ended, traces, came, Took::default(), &start))
    }

    /// What `check` comes to on the case that `found` shows, and on no other: a change of anything else leaves it broken.
    /// `None` as of [`Runner::again`]. To hear of the world that it is given too, ask a runner that has run nothing.
    pub fn came_of(&mut self, check: Check, found: &Found) -> Option<Came> {
        self.ctx.begin();
        self.ctx.watched.by.reads(Some(self.prog.info(check.decl()).span));
        match (check.of_values(self.prog), check, &found.case) {
            (Some(subject), _, Counterexample::Args(args)) => {
                property::run_with(&mut self.ctx, subject, args)?;
            }
            (None, Check::Law(l), case) => law::run_with(&mut self.ctx, l, case.clone())?,
            _ => return None,
        }
        Some(self.ctx.watched.take())
    }

    /// What the traces of `l` came to, without the tests that they start from: these may have gone where no trace goes. It
    /// is for a runner that watches ([`Runner::watching`]).
    pub fn came_of_traces(&mut self, l: LawId) -> Came {
        // A start that cannot be built is said by the check.
        let _ = self.ctx.given_of_law(l);
        self.ctx.keeps_only_ends();
        self.check(Check::Law(l)).came
    }

    /// All that the traces of `l` take from the laws that narrow their starts, without running them: the worlds that
    /// those laws let in are drawn and asked, no rule is called, and it counts for no check. `more` are the numbers of the
    /// traces that `l` went on with when it ran ([`Begun::more`]). Where this and what `l` itself reads are the same in
    /// two programs, `l` gives the same in both. `None`: the law has no such start.
    pub fn begun(&mut self, l: LawId, more: Range<u32>) -> Option<Begun> {
        self.ctx.begin();
        law::begun(&mut self.ctx, l, more)
    }

    fn judged(
        &self,
        check: Check,
        ended: Ended,
        mut traces: Traces,
        came: Came,
        took: Took,
        start: &Stopwatch,
    ) -> Judged {
        let Ended { status, mut diag, found, digest, pending } = ended;
        diag.iter_mut().for_each(|d| self.prog.blame(d));
        let begun = std::mem::take(&mut traces.begun);
        let evidence = match diag.as_ref().filter(|d| d.code == "B-FOREIGN") {
            Some(d) => Evidence::Assumed(d.found.clone().unwrap_or_else(|| "foreign".to_string())),
            None => Evidence::of(self.prog, check, &self.ctx.cfg, traces),
        };
        let digest = digest.filter(|_| self.ctx.cfg.digests);
        let case = found.as_ref().and_then(|found| found.json(self.prog));
        let micros = start.elapsed().as_micros();
        let (unmet, vacuous) = if status == Status::Pass {
            let asked = Asked::of(self.prog, check, &came);
            let all_refused = matches!(&evidence, Evidence::Traces(t) if t.all_refused());
            // Of a law that saw refusals alone, that is what there is to say.
            (if all_refused { Vec::new() } else { asked.unmet() }, all_refused || !asked.anything())
        } else {
            (Vec::new(), false)
        };
        let passed = CheckResult::passed(self.prog, check, evidence);
        let check = CheckResult { status, diag, digest, unmet, vacuous, took, case, pending, micros, ..passed };
        Judged { check, found, came, begun }
    }

    fn end(&mut self, check: Check, traces: &mut Traces) -> Ended {
        let ctx = &mut self.ctx;
        if let Some(subject) = check.of_values(self.prog) {
            return run_property(ctx, subject);
        }
        match check {
            Check::Row(table, i) => {
                let decl = self.prog.qualified(self.prog.info(check.decl()));
                match run_case(ctx, table, i, &decl) {
                    Ok((record, pending)) => Ended::pass(record.as_ref().map(Digest::from)).leaving(pending),
                    Err(d) => Ended::stopped(d),
                }
            }
            Check::Test(t) | Check::Property(t) => {
                let Ran { run, record, pending, .. } = ctx.end_of(t);
                let pass = || Ended::pass(record.as_ref().map(Digest::from)).leaving(pending);
                run.failure().map_or_else(pass, Ended::stopped)
            }
            Check::Law(l) => run_law(ctx, l, traces),
        }
    }
}
