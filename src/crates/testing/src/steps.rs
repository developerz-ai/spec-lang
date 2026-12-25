//! One run of a check, line by line: for whoever has read what is wrong and does not see why.

use crate::counterexample::Counterexample;
use crate::plan::Check;
use crate::property::run_with;
use crate::scenario::{Ctx, run_case};
use crate::trace::{Moves, Pair, replay};
use crate::watched::Together;
use spec_lang_types::Checked;
use spec_lang_world::Config;

/// Lines of a run that are written down.
const LINES: usize = 200;

/// The run of `check`, on the case that breaks it when it draws its cases: each call with what it was given and what
/// it gave, and in it what each statement bound, wrote or decided. `None` when there is no such run.
pub fn steps(program: &Checked, config: Config, check: Check, case: Option<&Counterexample>) -> Option<String> {
    let config = Config { jobs: 1, digests: false, ..config };
    let mut ctx = Ctx::watching(program, config, &Together::logging(LINES));
    match (check, case) {
        (Check::Row(table, i), _) => {
            let p = ctx.prog;
            // How it ends is known; what it does on the way is asked.
            table.rows(p).get(i)?;
            let _ = run_case(&mut ctx, table, i, &p.qualified(p.info(check.decl())));
        }
        (Check::Test(t), _) => drop(ctx.run_test(t, Vec::new())),
        (_, Some(Counterexample::Args(args))) => {
            drop(run_with(&mut ctx, check.of_values(&program.prog)?, args));
        }
        (Check::Law(l), Some(Counterexample::Trace(t))) => {
            let moves = Moves::of(ctx.prog, ctx.prog.law(l).trace()?.1);
            ctx.stand_at(l);
            drop(replay(&ctx, &moves, &t.start, t.seed, t.faults, &t.prefix, &t.steps));
        }
        (Check::Law(l), Some(Counterexample::Pair(t))) => {
            let moves = Moves::of_law(ctx.prog, l)?;
            ctx.stand_at(l);
            drop(Pair::replay(&ctx, &moves, &t.start, t.seed, &t.prefix, &t.turns));
        }
        _ => return None,
    }
    let (mut lines, more) = ctx.watched.by.lines();
    if more > 0 {
        lines.push(format!("... {more} more lines"));
    }
    (!lines.is_empty()).then(|| lines.join("\n"))
}
