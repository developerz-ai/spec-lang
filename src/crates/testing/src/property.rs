//! Property tests: parameters generated from their types, failures shrunk.

use crate::counterexample::{Counterexample, Ended};
use crate::found::{Found, Since};
use crate::generate::{Draw, value};
use crate::reach::Around;
use crate::report::Status;
use crate::scenario::Ctx;
use crate::shrink::candidates;
use spec_lang_diag::Diag;
use spec_lang_engine::display::show;
use spec_lang_engine::{Interp, Value};
use spec_lang_ir::*;
use spec_lang_world::parallel::{RunResult, decide};
use spec_lang_world::{Rng, Weight, seed_for};

/// Reruns allowed while shrinking one failure, and the evaluation steps they may take together: a run that has no end
/// is not worth 300 more.
const SHRINK_BUDGET: u32 = 300;
const SHRINK_STEPS: u64 = 5_000_000;

pub(crate) fn run_property(ctx: &mut Ctx<'_>, t: TestId) -> Ended {
    let program = ctx.program;
    let decl = ctx.prog.qualified(&ctx.prog.test(t).info);
    let cfg = ctx.cfg;
    let mentions = mentions(ctx.prog, DeclRef::Test(t));
    ctx.study(&mentions);
    let one = |ctx: &mut Ctx<'_>, run| {
        let (failure, record) = match args_of(ctx, t, &decl, run) {
            Err(d) => (Some(d), None),
            Ok(args) => {
                let ran = ctx.run_test(t, args.into_iter().map(Some).collect());
                (ran.run.failure(), ran.record)
            }
        };
        RunResult { tally: 0, failure, record }
    };
    let together = ctx.watched.together();
    let start = || Ctx::watching(program, cfg, &together).studied(&mentions);
    let merged = decide(cfg.runs, cfg.jobs, |d: &Diag| Weight::of(d.code), start, one);
    let Some((run, d)) = merged.first else {
        return Ended::pass(merged.digest);
    };
    // Without arguments that fail there is nothing to shrink.
    if Status::of(&d) != Status::Fail || d.code == "E-GEN" {
        return Ended::stopped(d);
    }
    // Generate that run's arguments again here and shrink them.
    let args = match args_of(ctx, t, &decl, run) {
        Ok(a) => a,
        Err(d) => return Ended::stopped(d),
    };
    let seed = seed_for(cfg.seed, &decl, u64::from(run));
    let how = format!("run {run} of {}, seed {seed} (base seed {})", cfg.runs, cfg.seed);
    let (args, d) = if cfg.verdict_only { (args, d) } else { shrink(ctx, t, args, d) };
    broken(ctx, t, args, d, how)
}

/// What `found` shows of the property; `None` when it holds there, or takes no such arguments.
pub(crate) fn again(ctx: &mut Ctx<'_>, t: TestId, found: Found, since: Since) -> Option<Ended> {
    let Counterexample::Args(args) = found.case else { return None };
    let params = &ctx.prog.test(t).params;
    let mut it = ctx.interp().ok()?;
    let fits = args.len() == params.len() && args.iter().zip(params).all(|(v, p)| conforms(&mut it, v, &p.ty));
    if !fits {
        return None;
    }
    let failure = ctx.run_test(t, args.iter().cloned().map(Some).collect()).run.failure();
    let d = failure.filter(|d| Status::of(d) == Status::Fail)?;
    let (args, d) = match since {
        Since::Nothing => (args, d),
        Since::Edits => shrink(ctx, t, args, d),
    };
    Some(broken(ctx, t, args, d, found.how))
}

fn broken(ctx: &Ctx<'_>, t: TestId, args: Vec<Value>, d: Diag, how: String) -> Ended {
    let test = ctx.prog.test(t);
    let shown = test.params.iter().zip(&args).map(|(p, v)| format!("{}: {}", p.name, show(ctx.prog, v)));
    let shown = shown.collect::<Vec<_>>().join(", ");
    let d = d.with_note(format!("counterexample: {}({shown})", test.info.name)).with_note(&how);
    Ended::broken_by(d, Found { case: Counterexample::Args(args), how, from: 0 })
}

fn conforms(it: &mut Interp<'_>, v: &Value, ty: &Ty) -> bool {
    matches!(it.conform_whole(v, ty), Ok(None))
}

/// The arguments of run number `run`: a pure function of the seed, the
/// test's name and the number.
pub(crate) fn args_of(ctx: &Ctx<'_>, t: TestId, decl: &str, run: u32) -> Result<Vec<Value>, Diag> {
    let mut rng = Rng::new(seed_for(ctx.cfg.seed, decl, u64::from(run)));
    let mut it = ctx.interp()?;
    let known = ctx.known()?;
    let mut draw = Draw::new(&mut rng, Around::default(), &ctx.shapes, &known);
    let mut args = Vec::new();
    for p in &ctx.prog.test(t).params {
        args.push(value(&mut it, &mut draw, &p.ty).map_err(|e| e.into_diag(p.span).in_decl(decl))?);
    }
    Ok(args)
}

fn shrink(ctx: &mut Ctx<'_>, t: TestId, mut args: Vec<Value>, mut d: Diag) -> (Vec<Value>, Diag) {
    let (mut budget, mut steps) = (SHRINK_BUDGET, SHRINK_STEPS);
    let tys: Vec<Ty> = ctx.prog.test(t).params.iter().map(|p| p.ty.clone()).collect();
    'outer: loop {
        for i in 0..args.len() {
            for c in candidates(&args[i]) {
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
                let ran = ctx.run_test(t, next.iter().cloned().map(Some).collect());
                steps = steps.saturating_sub(ran.steps);
                if let Some(nd) = ran.run.failure()
                    && nd.code == d.code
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
