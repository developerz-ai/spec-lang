//! What it took to try an edit.

use crate::test::Trial;
use spec_lang_cache::{self as runs, Runs};
use spec_lang_diag::contract::Cost;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Spent {
    pub(super) checks: runs::Cost,
    pub(super) steps: u64,
    /// Programs that were loaded.
    pub(super) loads: u32,
    /// Whether a check had too few steps to say whether the edit breaks it.
    pub(super) undecided: bool,
}

impl Spent {
    pub(super) fn of(runs: &Runs<'_>) -> Spent {
        Spent { checks: runs.cost, steps: runs.steps(), ..Spent::default() }
    }

    /// Of a program that was loaded and not run.
    pub(super) fn load() -> Spent {
        Spent { loads: 1, ..Spent::default() }
    }

    /// In evaluation steps, the programs that were loaded too.
    pub(super) fn work(&self, trial: &Trial<'_>) -> u64 {
        self.steps + u64::from(self.loads) * trial.loading
    }

    pub(super) fn add(&mut self, more: &Spent) {
        self.checks.ran += more.checks.ran;
        self.checks.cached += more.checks.cached;
        self.steps += more.steps;
        self.loads += more.loads;
        self.undecided |= more.undecided;
    }

    /// Into the `cost` of a search, as an edit that is offered or one that is not.
    pub(super) fn add_to(self, cost: &mut Cost, dropped: bool) {
        cost.ran += self.checks.ran;
        cost.cached += self.checks.cached;
        cost.steps += self.steps;
        cost.dropped += u32::from(dropped && !self.undecided);
        cost.untried += u32::from(self.undecided);
    }
}
