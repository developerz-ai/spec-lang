//! `test`: every `@cases` row, scenario, property and law of a program.

use crate::reply::{Diagnostics, Reply};
use crate::{Loaded, Stage};
use spec_lang_cache::{Store, Tested, run};
use spec_lang_diag::Diag;
use spec_lang_testing::{Config, Status, checks};
use spec_lang_types::Checked;
use spec_lang_wire::{Json, Object};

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
        let warnings = spec_lang_check::lint(&loaded.program.prog);
        Suite { loaded, warnings, deny_warnings }
    }

    /// Every check, or the pass kept of it.
    pub fn run(&self, config: Config, store: &Store) -> Tested {
        let program = &self.loaded.program;
        run(program, self.loaded.index(), &checks(&program.prog), config, store)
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
            let found = c.diag.as_ref().map(|d| diagnostics.push(d, sources));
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
            .set("blocked", report.count(Status::Blocked));
        let result = Object::new()
            .set("stage", Stage::Test.as_str())
            .set("settings", settings)
            .set("counts", counts)
            .set("checks", checks.into_iter().collect::<Json>())
            .set("cost", Object::new().set("ran", tested.cost.ran).set("cached", tested.cost.cached))
            .set_opt("cache", tested.cache.json());
        Reply::about(&self.loaded, "test", self.green(tested), result, diagnostics)
    }
}
