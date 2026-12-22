//! `test`: every `@cases` row, scenario, property and law of a program.

use crate::checks::names;
use crate::reply::{Diagnostics, Reply};
use crate::{Loaded, Stage};
use spec_lang_diag::Diag;
use spec_lang_testing::{Config, Report, Status, run_all};
use spec_lang_wire::{Json, Object};

/// A program that is ready for its tests: it checks, and is linted.
#[derive(Debug)]
pub struct Suite {
    pub loaded: Loaded,
    pub warnings: Vec<Diag>,
    /// A warning fails the program.
    pub deny_warnings: bool,
}

impl Suite {
    /// `loaded` has passed the check stage ([`crate::Project::check`]).
    pub fn of(loaded: Loaded, deny_warnings: bool) -> Suite {
        let warnings = spec_lang_check::lint(&loaded.program);
        Suite { loaded, warnings, deny_warnings }
    }

    pub fn run(&self, config: Config) -> Report {
        run_all(&self.loaded.program, config)
    }

    /// Whether a warning fails the program.
    pub fn denied(&self) -> bool {
        self.deny_warnings && !self.warnings.is_empty()
    }

    pub fn green(&self, report: &Report) -> bool {
        report.green() && !self.denied()
    }

    /// The warnings come first in the diagnostics; every other one is what a check found, and the check says which.
    pub fn reply(&self, report: &Report) -> Reply {
        let sources = &self.loaded.program.sources;
        let mut diagnostics = Diagnostics::of(&self.warnings, sources);
        let mut checks = Vec::new();
        for (c, name) in report.checks.iter().zip(names(&report.checks)) {
            let found = c.diag.as_ref().map(|d| diagnostics.push(d, sources));
            let check = Object::new()
                .set("check", name)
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
            .set("checks", checks.into_iter().collect::<Json>());
        Reply::about(&self.loaded, "test", self.green(report), result, diagnostics)
    }
}
