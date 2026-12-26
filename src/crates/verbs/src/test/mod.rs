//! `test`: the `@cases` rows, scenarios, properties and laws of a program, all or some.

mod ages;
mod choice;
mod coverage;
mod find;
mod given;
mod mutants;
mod no_law;
mod nothing;
mod on;
mod one_answer;
mod pending;
mod reads;
mod seldom;
mod special;
mod trial;
mod vacuous;

pub(crate) use choice::keys;
pub use choice::{all, declarations, named, since};
pub use coverage::with_coverage;
pub use find::{Answer, NoAnswer, Search, find};
pub(crate) use mutants::{Fate, Judge};
pub use mutants::{Fates, Mutants, Unnoticed, mutants};
use nothing::nothing_asked;
pub use on::{Divergence, NoParity, Parity, agree, on, with_parity};
use pending::{pending, pending_json};
use special::special;
pub(crate) use trial::{ALLOWED, Trial, is_red, like};
use vacuous::vacuous;

use crate::build::{foretold, said_of};
use crate::repair::{Among, repair};
use crate::reply::{Diagnostics, Reply};
use crate::{Loaded, Project, Stage};
use ages::ages;
use spec_lang_cache::{Follow, Replayed, Stops, Store, Tested, run_heard};
use spec_lang_diag::Diag;
use spec_lang_ir::laws::Narrowing;
use spec_lang_ir::{DeclRef, LawId, Program, stand_ins};
use spec_lang_syntax::SourceMap;
use spec_lang_testing::{Broke, Check, CheckResult, Config, Evidence, Kind, Status, checks};
use spec_lang_types::Checked;
use spec_lang_wire::{Json, Object, shown};
use std::collections::BTreeMap;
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
        let mut warnings = spec_lang_check::lint(&loaded.program.prog, &loaded.program.typed);
        warnings.extend(nothing_asked(&loaded));
        warnings.extend(foretold(&loaded.program.prog));
        Suite { loaded, warnings, deny_warnings }
    }

    /// Every check, or the pass kept of it.
    pub fn run(&self, config: Config, store: &Store) -> Tested {
        self.run_some(&checks(&self.loaded.program.prog), config, store)
    }

    /// `chosen` under one seed after another, until something is red. The report is that of the last seed, which is its
    /// [`Config::seed`].
    pub fn run_seeds(
        &self,
        chosen: &[Check],
        config: Config,
        seeds: RangeInclusive<u64>,
        store: &Store,
        fail_fast: bool,
    ) -> Tested {
        let run =
            |seed| self.run_heard(chosen, Config { seed, ..config }, store, Follow { fail_fast, ..Follow::default() });
        let mut tested = run(*seeds.start());
        for seed in seeds.skip(1) {
            if !tested.report.green() {
                break;
            }
            tested = tested.then(run(seed));
        }
        tested
    }

    pub fn run_some(&self, chosen: &[Check], config: Config, store: &Store) -> Tested {
        self.run_heard(chosen, config, store, Follow::default())
    }

    /// [`Suite::run_some`], for somebody who follows it ([`spec_lang_cache::run_heard`]).
    pub fn run_heard(&self, chosen: &[Check], config: Config, store: &Store, follow: Follow<'_>) -> Tested {
        run_heard(&self.loaded.program, self.loaded.index(), chosen, config, store, follow)
    }

    /// The checks that `names` name, or all without any; with a commit, those of them that could read something that is
    /// not as in that commit.
    pub fn chosen(
        &self,
        project: &Project,
        names: &[&str],
        rev: Option<&str>,
        config: &Config,
    ) -> Result<Vec<Check>, String> {
        let named = if names.is_empty() { all(&self.loaded) } else { named(&self.loaded, names)? };
        let Some(rev) = rev else { return Ok(named) };
        let differ = since(project, &self.loaded, rev, config)?;
        Ok(named.into_iter().filter(|c| differ.contains(c)).collect())
    }

    /// Say what a run alone does not: the edits that mend what is red, and as warnings the premises nobody met, the
    /// branches only an example needs and the tasks a test leaves waiting. `project` is the one the program is of, its
    /// unwritten edits made. `mends` says when nobody waits for those edits any more, `None` that nobody does at all.
    pub fn explain(
        &mut self,
        project: &Project,
        tested: &mut Tested,
        config: Config,
        store: &Store,
        mends: Option<Stops<'_>>,
    ) {
        if let Some(stops) = mends {
            repair(project, &self.loaded, &mut tested.report.checks, Among::All, config, store, stops);
        }
        self.warnings.extend(special(project, &self.loaded, tested, config, store));
        self.warnings.extend(vacuous(project, &self.loaded, tested, config, store, mends));
        self.warnings.extend(ages(&self.loaded, tested, self.not_chosen(tested) == 0, config, store));
        self.warnings.extend(pending(&self.loaded, tested));
    }

    /// How many checks of the program nobody asked for.
    pub fn not_chosen(&self, tested: &Tested) -> usize {
        checks(&self.loaded.program.prog).len().saturating_sub(tested.report.checks.len() + tested.left)
    }

    /// The warnings that fail the program: `red: 3 warnings are denied (--deny warnings): E-VACUOUS, W-LINT-WHY (2 times)`.
    pub fn denied(&self) -> Option<String> {
        if !self.deny_warnings || self.warnings.is_empty() {
            return None;
        }
        let mut codes: BTreeMap<&str, usize> = BTreeMap::new();
        self.warnings.iter().for_each(|d| *codes.entry(d.code).or_default() += 1);
        let code = |(code, n): (&str, usize)| if n == 1 { code.to_string() } else { format!("{code} ({n} times)") };
        let codes: Vec<String> = codes.into_iter().map(code).collect();
        let warnings = match self.warnings.len() {
            1 => "1 warning is".to_string(),
            n => format!("{n} warnings are"),
        };
        Some(format!("red: {warnings} denied (--deny warnings): {}", codes.join(", ")))
    }

    pub fn green(&self, tested: &Tested) -> bool {
        tested.report.green() && self.denied().is_none()
    }

    /// The warnings come first in the diagnostics; every other one is what a check found, and the check says which.
    pub fn reply(&self, tested: &Tested) -> Reply {
        let report = &tested.report;
        let p = &self.loaded.program.prog;
        let sources = &p.sources;
        let laws: BTreeMap<String, LawId> = p
            .own()
            .filter_map(|d| if let DeclRef::Law(l) = d { Some((p.qualified(p.info(d)), l)) } else { None })
            .collect();
        let narrowing = Narrowing::of(p);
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
                .set_opt("vacuous", c.vacuous.then_some(true))
                .set("evidence", c.evidence.to_string())
                .set_opt("traces", laws.get(&c.name).and_then(|l| traces(p, narrowing.by(*l), *l, &c.evidence)))
                .set_opt("diagnostic", found)
                .set_opt("earlier", c.earlier.then_some(true))
                .set_opt("pending", pending_json(p, c))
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
            .set_opt("vacuous", Some(report.vacuous()).filter(|n| *n > 0))
            .set("failed", report.count(Status::Fail))
            .set("blocked", report.count(Status::Blocked))
            .set_opt("notRun", Some(tested.left).filter(|n| *n > 0))
            .set_opt("notChosen", Some(self.not_chosen(tested)).filter(|n| *n > 0));
        let assumed: Vec<Object> =
            p.assumed().map(|(decl, reason)| Object::new().set("decl", decl).set("reason", reason)).collect();
        let stated: Vec<Object> =
            p.stated().map(|(decl, claim)| Object::new().set("decl", decl).set("claim", claim)).collect();
        let left_out: Vec<String> = self.loaded.not_read.iter().map(shown).collect();
        let result = Object::new()
            .set("stage", Stage::Test.as_str())
            .set("settings", settings)
            .set("counts", counts)
            .set_opt("says", self.denied())
            .set("checks", checks.into_iter().collect::<Json>())
            .set("cost", Object::new().set("ran", tested.cost.ran).set("cached", tested.cost.cached))
            .set_opt("noLawRuns", Some(&self.rules_without_a_law(tested)).filter(|rules| !rules.is_empty()))
            .set_opt("alwaysAnswered", Some(self.always_answered(tested)).filter(|asked| !asked.is_empty()))
            .set_opt("seldomAccepted", Some(self.rules_seldom_accepted(tested)).filter(|rules| !rules.is_empty()))
            .set_opt("assumed", Some(assumed).filter(|a| !a.is_empty()))
            .set_opt("stated", Some(stated).filter(|s| !s.is_empty()))
            .set_opt("cache", tested.cache.json())
            .set_opt("notRead", Some(&left_out).filter(|dirs| !dirs.is_empty()))
            .set_opt("ownLibraries", said_of(&stand_ins(&p.sources)));
        Reply::about(&self.loaded, "test", self.green(tested), result, diagnostics)
    }
}

/// One check that has ended, for whoever does not wait for the others: as in the reply, but its diagnostic is in it, and
/// has no mends yet and no guess at one.
pub fn ended(c: &CheckResult, sources: &SourceMap) -> Object {
    let mut diag = c.diag.clone();
    diag.as_mut().and_then(Diag::take_guess);
    Object::new()
        .set("event", "check")
        .set("check", &c.name)
        .set("kind", c.kind.as_str())
        .set("status", c.status.as_str().to_lowercase())
        .set_opt("vacuous", c.vacuous.then_some(true))
        .set_opt("diagnostic", diag.map(|d| d.json(sources)))
}

/// One that is red, before it has ended: a smaller case is looked for, and [`ended`] follows.
pub fn broke(name: &str, kind: Kind, broke: &Broke) -> Object {
    let object = Object::new().set("event", "red").set("check", name).set("kind", kind.as_str());
    object.set("on", &broke.on).set_opt("calls", broke.calls)
}

/// A run that begins because these files say something else than in the one before.
pub fn begins(number: u32, changed: &[String]) -> Object {
    Object::new().set("event", "run").set("number", number).set("changed", changed.iter().collect::<Json>())
}

/// What a law was judged on, and the other laws its start worlds rest on.
fn traces(p: &Program, narrowed_by: Vec<LawId>, l: LawId, evidence: &Evidence) -> Option<Object> {
    let Evidence::Traces(t) = evidence else { return None };
    let rests_on: Vec<Json> =
        narrowed_by.into_iter().filter(|k| *k != l).map(|k| p.qualified(&p.law(k).info).into()).collect();
    let closed_by: Vec<Json> = t.closed_by().into_iter().map(Json::from).collect();
    let counted = Object::new().set("judged", t.judged).set("steps", t.steps).set("lawful", t.lawful);
    let counted = counted
        .set_opt("faults", Some(t.faults).filter(|n| *n > 0))
        .set_opt("fair", t.fair.then_some(true))
        .set_opt("pairs", t.pairs.map(|_| true))
        .set_opt("met", t.pairs.and_then(|p| p.met))
        .set_opt("given", t.given.as_deref())
        .set("restsOn", rests_on);
    Some(counted.set_opt("closedBy", Some(closed_by).filter(|laws| !laws.is_empty())))
}

/// The answer to `--replay`: whether the case breaks its check still, and what the check says of it.
pub fn replayed(loaded: &Loaded<Checked>, handle: &str, replayed: &Replayed) -> Reply {
    let Replayed { check, broken } = replayed;
    let result = Object::new().set("replay", handle).set("check", check).set("breaks", broken.is_some());
    let diagnostics = Diagnostics::of(broken.as_slice(), &loaded.program.prog.sources);
    Reply::about(loaded, "test", broken.is_none(), result, diagnostics)
}
