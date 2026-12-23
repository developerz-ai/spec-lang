//! Property tests: parameters generated from their types, failures shrunk.

use crate::counterexample::{Counterexample, Ended};
use crate::generate::{Draw, Pools, value};
use crate::report::Status;
use crate::scenario::Ctx;
use crate::shrink::candidates;
use spec_lang_diag::Diag;
use spec_lang_engine::Value;
use spec_lang_engine::display::show;
use spec_lang_ir::*;
use spec_lang_world::parallel::{RunResult, first_failure};
use spec_lang_world::{Rng, seed_for};

/// Reruns allowed while shrinking one failure.
const SHRINK_BUDGET: u32 = 300;

pub(crate) fn run_property(ctx: &mut Ctx<'_>, t: TestId) -> Ended {
    let prog = ctx.prog;
    let test = prog.test(t);
    let decl = prog.qualified(&test.info);
    let cfg = ctx.cfg;
    let one = |ctx: &mut Ctx<'_>, run| {
        let (failure, record) = match args_of(ctx, t, &decl, run) {
            Err(d) => (Some((Status::Fail, d)), None),
            Ok(args) => {
                let ran = ctx.run_test(t, args.into_iter().map(Some).collect());
                (ran.run.failure(), ran.record)
            }
        };
        RunResult { tally: 0, failure, record }
    };
    let merged = first_failure(cfg.runs, cfg.jobs, || Ctx::new(prog, cfg), one);
    let Some((run, (status, d))) = merged.first else {
        return Ended::pass(merged.digest);
    };
    if status != Status::Fail || d.code == "E-GEN" {
        return Ended::stopped(status, d);
    }
    // Generate that run's arguments again here and shrink them.
    let args = match args_of(ctx, t, &decl, run) {
        Ok(a) => a,
        Err(d) => return Ended::stopped(Status::Fail, d),
    };
    let (args, d) = shrink(ctx, t, args, d);
    let shown: Vec<String> =
        test.params.iter().zip(&args).map(|(p, v)| format!("{}: {}", p.name, show(prog, v))).collect();
    let seed = seed_for(cfg.seed, &decl, u64::from(run));
    let d = d
        .with_note(format!("counterexample: {}({})", test.info.name, shown.join(", ")))
        .with_note(format!("run {run} of {}, seed {seed} (base seed {})", cfg.runs, cfg.seed));
    Ended::broken_by(d, Counterexample::Args(args))
}

/// The arguments of run number `run`: a pure function of the seed, the
/// test's name and the number.
fn args_of(ctx: &Ctx<'_>, t: TestId, decl: &str, run: u32) -> Result<Vec<Value>, Diag> {
    let mut rng = Rng::new(seed_for(ctx.cfg.seed, decl, u64::from(run)));
    let mut it = ctx.interp()?;
    let pools = Pools::default();
    let mut args = Vec::new();
    for p in &ctx.prog.test(t).params {
        let mut draw = Draw::new(&mut rng, &pools, &ctx.shapes);
        args.push(value(&mut it, &mut draw, &p.ty).map_err(|e| e.into_diag(p.span).in_decl(decl))?);
    }
    Ok(args)
}

fn shrink(ctx: &mut Ctx<'_>, t: TestId, mut args: Vec<Value>, mut d: Diag) -> (Vec<Value>, Diag) {
    let mut budget = SHRINK_BUDGET;
    let tys: Vec<Ty> = ctx.prog.test(t).params.iter().map(|p| p.ty.clone()).collect();
    'outer: loop {
        for i in 0..args.len() {
            for c in candidates(&args[i]) {
                if budget == 0 {
                    break 'outer;
                }
                budget -= 1;
                let Ok(mut it) = ctx.interp() else { break 'outer };
                if !matches!(it.conform(&c, &tys[i]), Ok(None)) {
                    continue;
                }
                let mut next = args.clone();
                next[i] = c;
                if let Some((Status::Fail, nd)) =
                    ctx.run_test(t, next.iter().cloned().map(Some).collect()).run.failure()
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
