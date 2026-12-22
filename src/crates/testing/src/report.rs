//! Results, and how a person reads them.

use crate::plan::Check;
use crate::premises::premises;
use spec_lang_diag::Diag;
use spec_lang_ir::Program;
use spec_lang_syntax::{SourceMap, Span};
use spec_lang_world::parallel::Tally;
use spec_lang_world::{Config, Digest, Weight};
use std::collections::BTreeSet;

/// The quickest to run first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Case,
    Test,
    Property,
    Law,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Case => "case",
            Kind::Test => "test",
            Kind::Property => "property",
            Kind::Law => "law",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Pass,
    Fail,
    Blocked,
}

impl Status {
    /// Of a check that this diagnostic ended.
    pub(crate) fn of(d: &Diag) -> Status {
        match Weight::of(d.code) {
            Weight::Failed => Status::Fail,
            Weight::Hole | Weight::Foreign => Status::Blocked,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Status::Pass => "pass",
            Status::Fail => "FAIL",
            Status::Blocked => "blocked",
        }
    }
}

/// How a check is known (card, Evidence). An example is one run; sampling
/// is many runs; neither is `proven`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Evidence {
    /// One run of a written example.
    Example,
    /// `n` generated runs.
    Sampled(u32),
    Traces(Traces),
    /// The check reached a `foreign` body (`foreign c "raylib#X"`): what it
    /// rests on is assumed until a backend runs it (card, Altitude is the form of the body).
    Assumed(String),
}

/// The random traces a law was asked about, counted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Traces {
    /// Those it was judged on. One whose start world the law's own parameters refute is not.
    pub judged: u32,
    /// The steps of the longest: the law was judged on every prefix of each.
    pub steps: u32,
    /// Those that started from a random world the types and laws allow; the others from one the rules reached.
    pub lawful: u32,
    /// The laws that were false of drawn worlds until a trace had none left to start from, by path.
    pub(crate) refused_by: BTreeSet<String>,
}

impl Traces {
    /// One trace of `steps` steps.
    pub(crate) fn one(steps: usize, lawful: bool) -> Self {
        let steps = u32::try_from(steps).unwrap_or(u32::MAX);
        Traces { judged: 1, steps, lawful: u32::from(lawful), refused_by: BTreeSet::new() }
    }

    /// The laws that left no drawn world to start from: the traces speak only of worlds the rules reached. Empty when
    /// one started from a drawn world, or none was drawn.
    pub fn closed_by(&self) -> Vec<&str> {
        self.refused_by.iter().filter(|_| self.lawful == 0).map(String::as_str).collect()
    }
}

impl Tally for Traces {
    fn add(&mut self, later: Self) {
        self.judged += later.judged;
        self.steps = self.steps.max(later.steps);
        self.lawful += later.lawful;
        self.refused_by.extend(later.refused_by);
    }
}

impl Evidence {
    /// What a check of this kind shows when it holds; `traces` counts those of a law.
    pub(crate) fn of(kind: Kind, c: &Config, traces: Traces) -> Evidence {
        match kind {
            Kind::Case | Kind::Test => Evidence::Example,
            Kind::Property => Evidence::Sampled(c.runs),
            Kind::Law => Evidence::Traces(traces),
        }
    }
}

impl std::fmt::Display for Evidence {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Evidence::Example => write!(f, "example"),
            Evidence::Sampled(n) => write!(f, "sampled({n})"),
            Evidence::Traces(traces) => {
                let Traces { judged, steps, lawful, .. } = traces;
                write!(f, "sampled({judged} traces of up to {steps} steps, ")?;
                let closed_by = traces.closed_by();
                if closed_by.is_empty() {
                    return write!(f, "{lawful} from lawful worlds)");
                }
                let names: Vec<String> =
                    closed_by.iter().map(|law| format!("`{}`", law.rsplit('.').next().unwrap_or(law))).collect();
                write!(f, "judged only from reached worlds: no drawn one satisfies {})", names.join(" and "))
            }
            Evidence::Assumed(foreign) => write!(f, "assumed ({foreign}: runs only on a backend)"),
        }
    }
}

/// One check: a case row, a scenario, a property or a law.
#[derive(Clone, Debug)]
pub struct CheckResult {
    pub module: String,
    pub kind: Kind,
    /// [`Check::name`].
    pub name: String,
    /// Declaration path: `todo.board.add`, `todo.laws.numbers_below_next`.
    pub decl: String,
    /// What was checked, in source terms: `"milk" -> true`.
    pub label: String,
    pub status: Status,
    pub evidence: Evidence,
    pub diag: Option<Diag>,
    /// What a passing check saw, when `Config::digests` asked for it.
    pub digest: Option<Digest>,
    /// It failed on a case an earlier run found, which the draws of this one need not show.
    pub earlier: bool,
    /// The premises, left of an `implies`, that no run met of a check that passed: by their number in its text.
    pub unmet: Vec<u32>,
    pub micros: u128,
}

impl CheckResult {
    /// That `check` holds, as `evidence` shows.
    pub(crate) fn passed(prog: &Program, check: Check, evidence: Evidence) -> Self {
        let info = prog.info(check.decl());
        CheckResult {
            module: prog.module(info.module).name.clone(),
            kind: check.kind(),
            name: check.name(prog),
            decl: prog.qualified(info),
            label: check.label(prog),
            status: Status::Pass,
            evidence,
            diag: None,
            digest: None,
            earlier: false,
            unmet: Vec::new(),
            micros: 0,
        }
    }

    /// Where the premises stand that no run met.
    pub fn unmet_at(&self, prog: &Program, check: Check) -> Vec<Span> {
        let all = premises(prog, check);
        self.unmet.iter().filter_map(|i| Some(all.get(*i as usize)?.if_so)).collect()
    }

    pub fn blocked_by_foreign(&self) -> bool {
        self.status == Status::Blocked && self.diag.as_ref().is_some_and(|d| d.code == "B-FOREIGN")
    }
}

/// Every check of a run.
#[derive(Debug)]
pub struct Report {
    pub config: Config,
    pub checks: Vec<CheckResult>,
    pub micros: u128,
}

impl Report {
    pub fn count(&self, s: Status) -> usize {
        self.checks.iter().filter(|c| c.status == s).count()
    }

    /// No check failed, and every blocked one is blocked by a `foreign`
    /// body (`B-FOREIGN`), which only a backend can run. A check blocked by a
    /// `?hole` or by a failing `@given` parent is not green.
    pub fn green(&self) -> bool {
        self.checks.iter().all(|c| c.status == Status::Pass || c.blocked_by_foreign())
    }

    /// The seed, and how much was sampled of what the checks sample.
    pub fn settings(&self) -> String {
        let c = &self.config;
        let has = |kind: Kind| self.checks.iter().any(|check| check.kind == kind);
        let mut out = format!("seed {}", c.seed);
        if has(Kind::Property) {
            out += &format!("; {} runs a property", c.runs);
        }
        if has(Kind::Law) {
            out += &format!("; {} traces of up to {} calls a law", c.traces, c.steps);
        }
        out
    }

    pub fn summary(&self) -> String {
        format!(
            "{} check{}: {} passed, {} failed, {} blocked in {:.2}s",
            self.checks.len(),
            if self.checks.len() == 1 { "" } else { "s" },
            self.count(Status::Pass),
            self.count(Status::Fail),
            self.count(Status::Blocked),
            self.micros as f64 / 1e6
        )
    }

    /// One line per check, grouped by module; failures followed by their diagnostic, or by the check that has it when
    /// the cause is the same.
    pub fn human(&self, map: &SourceMap) -> String {
        let mut out = String::new();
        let mut module = "";
        let width = self.checks.iter().map(|c| c.label.chars().count() + c.decl.len()).max().unwrap_or(0).min(90);
        for (i, c) in self.checks.iter().enumerate() {
            if c.module != module {
                module = &c.module;
                out.push_str(&format!("  {module}\n"));
            }
            let what = format!("{} {}", c.decl.rsplit('.').next().unwrap_or(""), c.label);
            out.push_str(&format!(
                "    {:<7} {:<8} {:<w$}  {}\n",
                c.status.as_str(),
                c.kind.as_str(),
                what.trim_end(),
                c.evidence,
                w = width.max(20)
            ));
            let Some(d) = &c.diag else { continue };
            let same = |c: &&CheckResult| c.diag.as_ref().is_some_and(|first| d.has_the_cause_of(first));
            if let Some(first) = self.checks[..i].iter().find(same) {
                out.push_str(&format!("        {}: as {}\n", d.code, first.name));
            } else {
                for line in d.human(map).lines() {
                    out.push_str(&format!("        {line}\n"));
                }
            }
        }
        out
    }
}
