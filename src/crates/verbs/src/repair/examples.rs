//! The short examples that pass, asked before a long run that does not: most edits of a program break something near
//! them, which such an example shows for a small part of the steps.

use super::asked::could_change;
use super::spent::Spent;
use crate::Loaded;
use crate::test::{Trial, is_red, like};
use spec_lang_mutate::Mutant;
use spec_lang_testing::{Allowance, Came, Check, Kind, Runner, Status, checks};
use spec_lang_types::Checked;

/// Evaluation steps of a red check for which it is worth it to ask the examples first.
const LONG: u64 = 2_000;
/// They take this part of its steps together, so an edit they say nothing of costs little more for them.
const PART: u64 = 16;

struct Example {
    check: Check,
    came: Came,
    steps: u64,
}

/// The shortest first.
pub(super) struct Examples {
    each: Vec<Example>,
    /// What any run of one may take with an edit.
    allowed: Allowance,
}

impl Examples {
    /// Those of the program without an edit, for a red check that took so many steps.
    pub(super) fn of(trial: &Trial<'_>, steps: u64) -> Examples {
        let program = &trial.base.program;
        let mut each = Vec::new();
        let mut runner = Runner::tracing(program, trial.config, Allowance { together: steps, each: steps / PART });
        if steps >= LONG {
            let kinds = |c: &Check| matches!(c.kind(), Kind::Case | Kind::Test);
            for check in checks(&program.prog).into_iter().filter(kinds) {
                let before = runner.steps();
                let judged = runner.check(check);
                if judged.check.status == Status::Pass {
                    each.push(Example { check, came: judged.came, steps: runner.steps() - before });
                }
            }
        }
        each.sort_by_key(|e| e.steps);
        let mut together = 0;
        each.retain(|e| {
            together += e.steps;
            together <= steps / PART
        });
        let longest = each.last().map_or(0, |e| e.steps);
        Examples { each, allowed: like(longest, Allowance { together: u64::MAX, each: steps }) }
    }

    /// Whether one that could be another run with the edit is red with it. An edit is inside a body, so the checks of
    /// both programs are the same.
    pub(super) fn refute(&self, trial: &Trial<'_>, m: &Mutant, mended: &Loaded<Checked>) -> (bool, Spent) {
        let p = &trial.base.program.prog;
        let mut runner = Runner::allowed(&mended.program, trial.config, self.allowed);
        let mut asked = self.each.iter().filter(|e| could_change(p, &e.came, m));
        let mut spent = Spent::default();
        let is_refuted = asked.any(|e| {
            spent.checks.ran += 1;
            is_red(&runner.check(e.check).check)
        });
        spent.steps = runner.steps();
        (is_refuted, spent)
    }
}
