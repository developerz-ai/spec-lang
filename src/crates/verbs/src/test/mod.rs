//! `test`: the `@cases` rows, scenarios, properties and laws of a program, all or some.

mod choice;
mod mutants;
mod on;
mod special;
mod trial;

pub(crate) use choice::keys;
pub use choice::{all, declarations, named, since};
pub use mutants::{Fates, Mutants, Unnoticed, mutants};
pub use on::{Divergence, NoParity, Parity, agree, on, with_parity};
pub use special::special;

use crate::reply::{Diagnostics, Reply};
use crate::{Loaded, Stage};
use spec_lang_cache::{Store, Tested, run};
use spec_lang_diag::Diag;
use spec_lang_testing::{Check, Config, Status, checks};
use spec_lang_types::Checked;
use spec_lang_wire::{Json, Object};
use std::ops::RangeInclusive;

/// A program that is ready for its tests: it checks, and is linted.
#[derive(Debug)]
pub struct Suite {
    pub loaded: Loaded<Checked>,
    pub warnings: Vec<Diag>,
    /// A warning fails the program.
    pub deny_warnings: bool,
}

impl Suite {
    pub fn of(loaded: Loaded<Checked>, deny_warnings: bool) -> Suite {
        let p = &loaded.program.prog;
        let mut warnings = spec_lang_check::lint(p);
        if let (true, Some(first)) =
            (checks(p).is_empty(), p.own().find(|d| p.module(p.info(*d).module).library.is_none()))
        {
            let nothing = "no `@cases` row, no test and no law: nothing the program says is tried";
            warnings.push(Diag::warning("W-LINT-NO-CHECK", p.info(first).span, nothing));
        }
        Suite { loaded, warnings, deny_warnings }
    }

    /// Every check, or the pass kept of it.
    pub fn run(&self, config: Config, store: &Store) -> Tested {
        self.run_some(&checks(&self.loaded.program.prog), config, store)
    }

    /// The sampled checks of `chosen` under one seed after another, the others once, until something is red. The report
    /// is that of the last seed, which is its [`Config::seed`].
    pub fn run_seeds(&self, chosen: &[Check], config: Config, seeds: RangeInclusive<u64>, store: &Store) -> Tested {
        let is_drawn = |c: &Check| matches!(c, Check::Property(_) | Check::Law(_));
        let drawn: Vec<Check> = chosen.iter().copied().filter(is_drawn).collect();
        let mut tested = self.run_some(chosen, Config { seed: *seeds.start(), ..config }, store);
        for seed in seeds.skip(1) {
            if !tested.report.green() || drawn.is_empty() {
                break;
            }
            let next = self.run_some(&drawn, Config { seed, ..config }, store);
            tested = tested.then(next);
        }
        tested
    }

    pub fn run_some(&self, chosen: &[Check], config: Config, store: &Store) -> Tested {
        run(&self.loaded.program, self.loaded.index(), chosen, config, store)
    }

    /// How many checks of the program are not in the report.
    pub fn not_chosen(&self, tested: &Tested) -> usize {
        checks(&self.loaded.program.prog).len().saturating_sub(tested.report.checks.len())
    }

    /// Whether a warning fails the program.
    pub fn denied(&self) -> bool {
        self.deny_warnings && !self.warnings.is_empty()
    }

    pub fn green(&self, tested: &Tested) -> bool {
        tested.report.green() && !self.denied()
    }

    /// The warnings come first in the diagnostics; every other one is what a check found, and the check says which.
    pub fn reply(&self, tested: &Tested) -> Reply {
        let report = &tested.report;
        let sources = &self.loaded.program.prog.sources;
        let mut diagnostics = Diagnostics::of(&self.warnings, sources);
        let mut checks = Vec::new();
        for c in &report.checks {
            let found = c.diag.as_ref().map(|d| diagnostics.of_check(&c.name, d, sources));
            let check = Object::new()
                .set("check", &c.name)
                .set("kind", c.kind.as_str())
                .set("decl", &c.decl)
                .set("label", &c.label)
                .set("status", c.status.as_str().to_lowercase())
                .set("evidence", c.evidence.to_string())
                .set_opt("diagnostic", found)
                .set_opt("digest", c.digest.map(|d| d.to_string()));
            checks.push(check);
        }
        let Config { seed, runs, traces, steps, .. } = report.config;
        let settings = Object::new()
            .set("seed", seed)
            .set("runs", runs)
            .set("traces", traces)
            .set("steps", steps)
            .set("denyWarnings", self.deny_warnings);
        let counts = Object::new()
            .set("passed", report.count(Status::Pass))
            .set("failed", report.count(Status::Fail))
            .set("blocked", report.count(Status::Blocked))
            .set_opt("notChosen", Some(self.not_chosen(tested)).filter(|n| *n > 0));
        let left_out: Vec<String> = self.loaded.not_read.iter().map(|dir| dir.display().to_string()).collect();
        let result = Object::new()
            .set("stage", Stage::Test.as_str())
            .set("settings", settings)
            .set("counts", counts)
            .set("checks", checks.into_iter().collect::<Json>())
            .set("cost", Object::new().set("ran", tested.cost.ran).set("cached", tested.cost.cached))
            .set_opt("cache", tested.cache.json())
            .set_opt("notRead", Some(&left_out).filter(|dirs| !dirs.is_empty()));
        Reply::about(&self.loaded, "test", self.green(tested), result, diagnostics)
    }
}
