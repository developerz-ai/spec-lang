//! What must hold of any values: a test with parameters, and a law without a trace. The parameters are generated from
//! their types, failures shrunk.

use crate::counterexample::{Broke, Counterexample, Ended, SLOW, Says};
use crate::drawn::{Drawn, Question};
use crate::found::{Found, Since};
use crate::generate::{Draw, value};
use crate::law::claim;
use crate::pending::{FirstPending, Pending};
use crate::reach::Around;
use crate::report::{Status, Traces};
use crate::scenario::Ctx;
use crate::shrink::{candidates, fails_alike};
use spec_lang_diag::Diag;
use spec_lang_engine::display::{exact, show_param};
use spec_lang_engine::{Env, Interp, Value};
use spec_lang_ir::*;
use spec_lang_world::parallel::{Merged, RunResult};
use spec_lang_world::{Record, Rng, Weight, seed_for};

/// Reruns allowed while shrinking one failure, and the evaluation steps they may take together: a run that has no end
/// is not worth 300 more.
const SHRINK_BUDGET: u32 = 300;
const SHRINK_STEPS: u64 = 5_000_000;

/// What is run with drawn values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Subject {
    /// A test with parameters: its steps, from its `@given` world.
    Test(TestId),
    /// A law without a trace: its claim, in the initial world.
    Law(LawId),
}

/// How it ended with one set of values.
struct Ran {
    failure: Option<Diag>,
    record: Option<Record>,
    pending: Vec<Pending>,
    /// The evaluation steps it took.
    steps: u64,
}

impl Subject {
    pub(crate) fn decl(self) -> DeclRef {
        match self {
            Subject::Test(t) => DeclRef::Test(t),
            Subject::Law(l) => DeclRef::Law(l),
        }
    }

    fn params(self, prog: &Program) -> &[Param] {
        match self {
            Subject::Test(t) => &prog.test(t).params,
            Subject::Law(l) => &prog.law(l).params,
        }
    }

    /// Whether it has values to draw. A law without a parameter has none: there is one way to ask it.
    pub(crate) fn is_drawn(self, prog: &Program) -> bool {
        !self.params(prog).is_empty()
    }

    fn with(self, ctx: &mut Ctx<'_>, args: Vec<Value>) -> Ran {
        match self {
            Subject::Test(t) => {
                let ran = ctx.run_test(t, args.into_iter().map(Some).collect());
                Ran { failure: ran.run.failure(), record: ran.record, pending: ran.pending, steps: ran.steps }
            }
            Subject::Law(l) => law_of(ctx, l, &args),
        }
    }
}

/// The claim of a law with these values, which are what its run saw.
fn law_of(ctx: &Ctx<'_>, l: LawId, args: &[Value]) -> Ran {
    let law = ctx.prog.law(l);
    let mut it = match ctx.interp() {
        Ok(it) => it,
        Err(d) => return Ran { failure: Some(d), record: None, pending: Vec::new(), steps: 0 },
    };
    let (mut env, mut record) = (Env::default(), Record::default());
    for (p, v) in law.params.iter().zip(args) {
        env.push(p.name, v.clone());
        if ctx.cfg.digests {
            record.value(&p.name, &exact(ctx.prog, v));
        }
    }
    let left = it.steps_left();
    let how = claim(ctx, law, &mut it, &mut env);
    let failure = how.map(|how| how.of_values(law).in_decl(&ctx.prog.qualified(&law.info)));
    Ran { failure, record: ctx.cfg.digests.then_some(record), pending: Vec::new(), steps: left - it.steps_left() }
}

pub(crate) fn run_property(ctx: &mut Ctx<'_>, subject: Subject) -> Ended {
    let asks = OverValues::of(ctx, subject);
    Drawn::of(ctx, asks).run(ctx, &mut Traces::default())
}

/// A test with parameters or a law of values, and the values that it is asked of.
pub(crate) struct OverValues {
    subject: Subject,
    /// The path of its declaration.
    decl: String,
    mentions: Mentions,
    runs: u32,
}

impl OverValues {
    pub(crate) fn of(ctx: &Ctx<'_>, subject: Subject) -> Self {
        let decl = ctx.prog.qualified(ctx.prog.info(subject.decl()));
        let runs = if subject.is_drawn(ctx.prog) { ctx.cfg.runs } else { 1 };
        OverValues { subject, decl, mentions: mentions(ctx.prog, subject.decl()), runs }
    }
}

impl<'p> Question<'p> for OverValues {
    type Failure = Diag;
    type Tally = FirstPending;

    fn size(&self) -> u32 {
        self.runs
    }

    fn prepare(&self, ctx: &mut Ctx<'p>) {
        ctx.study(&self.mentions);
    }

    fn one(&self, ctx: &mut Ctx<'p>, i: u32) -> RunResult<Diag, FirstPending> {
        let (failure, record, pending) = match args_of(ctx, self.subject, &self.decl, i) {
            Err(d) => (Some(d), None, Vec::new()),
            Ok(args) => {
                ctx.watched.by.held(&args);
                let ran = self.subject.with(ctx, args);
                (ran.failure, ran.record, ran.pending)
            }
        };
        RunResult { tally: FirstPending(pending), failure, record }
    }

    fn weigh(failure: &Diag) -> Weight {
        Weight::of(failure.code)
    }

    fn end(&self, ctx: &mut Ctx<'p>, merged: Merged<Diag, FirstPending>, _: &mut Traces, says: Says<'_>) -> Ended {
        let (subject, cfg) = (self.subject, ctx.cfg);
        let Some((run, d)) = merged.first else {
            return Ended::pass(merged.digest).leaving(merged.tally.0);
        };
        // Without arguments that fail there is nothing to shrink.
        if Status::of(&d) != Status::Fail || d.code == "E-GEN" || !subject.is_drawn(ctx.prog) {
            return Ended::stopped(d);
        }
        self.prepare(ctx);
        let args = match args_of(ctx, subject, &self.decl, run) {
            Ok(a) => a,
            Err(d) => return Ended::stopped(d),
        };
        let seed = seed_for(cfg.seed, &self.decl, u64::from(run));
        let how = format!("run {run} of {}, seed {seed} (base seed {})", self.runs, cfg.seed);
        let (args, d) = if cfg.verdict_only { (args, d) } else { shrink(ctx, subject, args, d, &how, says) };
        broken(ctx, subject, args, d, how)
    }
}

/// What `found` shows of the property; `None` when it holds there, or takes no such arguments.
pub(crate) fn again(ctx: &mut Ctx<'_>, subject: Subject, found: Found, since: Since, says: Says<'_>) -> Option<Ended> {
    let Counterexample::Args(args) = found.case else { return None };
    let params = subject.params(ctx.prog);
    let mut it = ctx.interp().ok()?;
    let fits = args.len() == params.len() && args.iter().zip(params).all(|(v, p)| conforms(&mut it, v, &p.ty));
    if !fits {
        return None;
    }
    let d = run_with(ctx, subject, &args)?;
    let (args, d) = match since {
        Since::Nothing => (args, d),
        Since::Edits => shrink(ctx, subject, args, d, &found.how, says),
    };
    Some(broken(ctx, subject, args, d, found.how))
}

/// Runs it with these values, for whoever watches; the diagnostic when it fails.
pub(crate) fn run_with(ctx: &mut Ctx<'_>, subject: Subject, args: &[Value]) -> Option<Diag> {
    subject.with(ctx, args.to_vec()).failure.filter(|d| Status::of(d) == Status::Fail)
}

fn broken(ctx: &Ctx<'_>, subject: Subject, args: Vec<Value>, d: Diag, how: String) -> Ended {
    let (params, name) = (subject.params(ctx.prog), &ctx.prog.info(subject.decl()).name);
    let shown = params.iter().zip(&args).map(|(p, v)| format!("{}: {}", p.name, show_param(ctx.prog, p, v)));
    let shown = shown.collect::<Vec<_>>().join(", ");
    let d = d.with_note(format!("counterexample: {name}({shown})")).with_note(&how);
    Ended::broken_by(d, Found { case: Counterexample::Args(args), how, from: 0 })
}

fn conforms(it: &mut Interp<'_>, v: &Value, ty: &Ty) -> bool {
    matches!(it.conform_whole(v, ty), Ok(None))
}

/// The values of run number `run`: a pure function of the seed, the declaration's name and the number.
pub(crate) fn args_of(ctx: &Ctx<'_>, subject: Subject, decl: &str, run: u32) -> Result<Vec<Value>, Diag> {
    let mut rng = Rng::new(seed_for(ctx.cfg.seed, decl, u64::from(run)));
    let mut it = ctx.interp()?;
    let known = ctx.known()?;
    let mut draw = Draw::new(&mut rng, Around::default(), &ctx.fits, ctx.marks, &known).growing(ctx.growth);
    let mut args = Vec::new();
    for p in subject.params(ctx.prog) {
        args.push(value(&mut it, &mut draw, &p.ty, ctx.marks.param(p)).map_err(|e| e.into_diag(p.span).in_decl(decl))?);
    }
    Ok(args)
}

/// The smallest values found that fail as `args` do, `on` being the run they are of.
fn shrink(
    ctx: &mut Ctx<'_>,
    subject: Subject,
    mut args: Vec<Value>,
    mut d: Diag,
    on: &str,
    says: Says<'_>,
) -> (Vec<Value>, Diag) {
    let (mut budget, mut steps) = (SHRINK_BUDGET, SHRINK_STEPS);
    if d.limit.is_some() || subject.with(ctx, args.clone()).steps >= SLOW {
        says(Broke { on: on.into(), calls: None, diag: d.clone() });
    }
    let tys: Vec<Ty> = subject.params(ctx.prog).iter().map(|p| p.ty.clone()).collect();
    if d.limit.is_some() {
        return smallest_at_once(ctx, subject, &tys, args, d);
    }
    'outer: loop {
        for i in 0..args.len() {
            for c in candidates(&args[i], ctx.fits.tables()) {
                if budget == 0 || steps == 0 {
                    break 'outer;
                }
                budget -= 1;
                let Ok(mut it) = ctx.interp() else { break 'outer };
                if !conforms(&mut it, &c, &tys[i]) {
                    continue;
                }
                let mut next = args.clone();
                next[i] = c;
                let ran = subject.with(ctx, next.clone());
                steps = steps.saturating_sub(ran.steps);
                if let Some(nd) = ran.failure
                    && fails_alike(&d, &nd)
                {
                    args = next;
                    d = nd;
                    continue 'outer;
                }
            }
        }
        break;
    }
    (args, d)
}

/// The same for a run that came to a limit, as each that fails like it does: one more is made for each argument, with the
/// smallest value there is instead of it.
fn smallest_at_once(
    ctx: &mut Ctx<'_>,
    subject: Subject,
    tys: &[Ty],
    mut args: Vec<Value>,
    mut d: Diag,
) -> (Vec<Value>, Diag) {
    for (i, ty) in tys.iter().enumerate() {
        let Ok(mut it) = ctx.interp() else { break };
        let smallest = candidates(&args[i], ctx.fits.tables()).into_iter().find(|c| conforms(&mut it, c, ty));
        let Some(smallest) = smallest else { continue };
        let mut next = args.clone();
        next[i] = smallest;
        if let Some(nd) = subject.with(ctx, next.clone()).failure
            && fails_alike(&d, &nd)
        {
            (args, d) = (next, nd);
        }
    }
    (args, d)
}
