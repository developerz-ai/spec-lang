//! Results, and how a person reads them.

use crate::plan::Check;
use spec_lang_diag::Diag;
use spec_lang_ir::Program;
use spec_lang_syntax::SourceMap;
use spec_lang_world::{Config, Digest, Weight};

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
    /// `traces` random traces of up to `steps` steps, `lawful` of them from
    /// a random world the types and laws allow, the rest from reached worlds.
    Traces { traces: u32, steps: u32, lawful: u32 },
    /// The check reached a `foreign` body (`foreign c "raylib#X"`): what it
    /// rests on is assumed until a backend runs it (card, Altitude is the form of the body).
    Assumed(String),
}

impl Evidence {
    /// What a check of this kind shows when it holds; `lawful` counts the traces from a random world.
    pub(crate) fn of(kind: Kind, c: &Config, lawful: u32) -> Evidence {
        match kind {
            Kind::Case | Kind::Test => Evidence::Example,
            Kind::Property => Evidence::Sampled(c.runs),
            Kind::Law => Evidence::Traces { traces: c.traces, steps: c.steps, lawful },
        }
    }
}

impl std::fmt::Display for Evidence {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Evidence::Example => write!(f, "example"),
            Evidence::Sampled(n) => write!(f, "sampled({n})"),
            Evidence::Traces { traces, steps, lawful } => {
                write!(f, "sampled({traces} traces x {steps} steps, {lawful} from lawful worlds)")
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
            micros: 0,
        }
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

    /// The header line naming every count and the seed.
    pub fn settings(&self) -> String {
        let c = &self.config;
        format!(
            "seed {}; properties {} runs; laws {} traces x {} steps, even ones from a start reached by up to {} random calls, odd ones from a random world the types and laws allow",
            c.seed, c.runs, c.traces, c.steps, c.prefix
        )
    }

    pub fn summary(&self) -> String {
        format!(
            "{} checks: {} passed, {} failed, {} blocked in {:.2}s",
            self.checks.len(),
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
