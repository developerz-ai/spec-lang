//! Results, and how a person reads them.

use crate::counterexample::Broke;
use crate::pending::Pending;
use crate::plan::Check;
use crate::premises::{Premise, premises};
use spec_lang_diag::{Diag, Limit};
use spec_lang_engine::watch::Took;
use spec_lang_ir::Program;
use spec_lang_ir::laws::{is_prompt, looks_ahead};
use spec_lang_syntax::SourceMap;
use spec_lang_wire::Json;
use spec_lang_world::parallel::Tally;
use spec_lang_world::{Config, Digest, Weight};
use std::collections::BTreeSet;
use std::ops::Range;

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
    /// The steps of the longest: the law was judged on every prefix of each, or on all of it where it asks what comes
    /// after.
    pub steps: u32,
    /// The most time that passed in one, in nanoseconds. What its start lays in the past counts from there.
    pub lasted: i128,
    /// Those that started from a random world the types and laws allow; the others from one the rules reached, or all
    /// from the one of `given`.
    pub lawful: u32,
    /// Those beside them in which one thing goes wrong with a task, a thing at a call: a law of a trace without a task
    /// that calls out has none.
    pub faults: u32,
    /// The law asks what comes after a trace, and rests on a fair end: nobody calls, nothing goes wrong.
    pub fair: bool,
    /// It asks by when, and rests on a fair clock too: time passes in its traces only while nothing waits.
    pub prompt: bool,
    /// What the law's `@given` says, when every trace started there.
    pub given: Option<String>,
    /// The laws that were false of drawn worlds until a trace had none left to start from, by path.
    pub(crate) refused_by: BTreeSet<String>,
    /// What came of the calls of each rule the law's trace names, in that order.
    pub calls: Vec<Calls>,
    /// Of a law that compares two traces: all the above counts pairs of them, and this what only pairs have.
    pub pairs: Option<Pairs>,
    /// No evidence: whoever keeps results is told of it apart ([`crate::Judged::begun`]).
    pub(crate) begun: Begun,
}

/// What the traces of a law took from the laws that narrow their starts ([`crate::Runner::begun`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Begun {
    /// Of each trace with a drawn start, in the order of the traces.
    pub says: Vec<String>,
    /// To draw those starts, and to ask the laws about them.
    pub took: Took,
    /// The numbers of the traces that the law went on with, for those before them had called a rule in vain.
    pub more: Range<u32>,
}

impl Begun {
    pub(crate) fn goes_on(&mut self, more: Range<u32>) {
        self.more = if self.more.is_empty() { more } else { self.more.start..more.end };
    }

    /// Of one trace, or some: only all of them together go on.
    fn add(&mut self, later: Begun) {
        self.says.extend(later.says);
        self.took = self.took.and(later.took);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pairs {
    /// In how many a left side of `implies` in the law was true once the two had parted; `None` for a law without one.
    pub met: Option<u32>,
}

/// What came of the calls of one rule.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Calls {
    pub accepted: u32,
    /// How many were refused with the error of each clause ([`spec_lang_ir::RuleDecl::clauses`]), counted at the first one
    /// that has it; the last number is of those that failed with another.
    pub refused: Vec<u32>,
}

impl Calls {
    /// It was called, and never accepted.
    pub fn all_refused(&self) -> bool {
        self.accepted == 0 && self.refused.iter().any(|n| *n > 0)
    }
}

impl Traces {
    /// The laws that left no drawn world to start from: the traces speak only of worlds the rules reached. Empty when
    /// one started from a drawn world, or none was drawn.
    pub fn closed_by(&self) -> Vec<&str> {
        self.refused_by.iter().filter(|_| self.lawful == 0).map(String::as_str).collect()
    }

    /// Calls were made, and not one was accepted: the law was asked about refusals alone.
    pub(crate) fn all_refused(&self) -> bool {
        self.calls.iter().any(Calls::all_refused) && self.calls.iter().all(|c| c.accepted == 0)
    }
}

impl Tally for Traces {
    fn add(&mut self, later: Self) {
        self.judged += later.judged;
        self.steps = self.steps.max(later.steps);
        self.lasted = self.lasted.max(later.lasted);
        self.lawful += later.lawful;
        self.faults += later.faults;
        self.given = self.given.take().or(later.given);
        self.refused_by.extend(later.refused_by);
        self.begun.add(later.begun);
        self.pairs = match (self.pairs, later.pairs) {
            (Some(a), Some(b)) => Some(Pairs { met: a.met.zip(b.met).map(|(a, b)| a + b) }),
            (one, other) => one.or(other),
        };
        let most = self.calls.len().max(later.calls.len());
        self.calls.resize(most, Calls::default());
        for (mine, more) in self.calls.iter_mut().zip(later.calls) {
            mine.accepted += more.accepted;
            mine.refused.resize(mine.refused.len().max(more.refused.len()), 0);
            mine.refused.iter_mut().zip(more.refused).for_each(|(a, b)| *a += b);
        }
    }
}

impl Evidence {
    /// What a check shows when it holds; `traces` counts those of a law over them.
    pub(crate) fn of(prog: &Program, check: Check, c: &Config, traces: Traces) -> Evidence {
        match (check.of_values(prog), check) {
            (Some(subject), _) if subject.is_drawn(prog) => Evidence::Sampled(c.runs),
            (None, Check::Law(l)) => {
                let (fair, prompt) = (!looks_ahead(prog, l).is_empty(), is_prompt(prog, l));
                Evidence::Traces(Traces { fair, prompt, ..traces })
            }
            _ => Evidence::Example,
        }
    }
}

impl std::fmt::Display for Evidence {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Evidence::Example => write!(f, "example"),
            Evidence::Sampled(n) => write!(f, "sampled({n})"),
            Evidence::Traces(traces) => {
                let Traces { judged, steps, lawful, pairs, .. } = traces;
                let of = if pairs.is_some() { "pairs of traces" } else { "traces" };
                write!(f, "sampled({judged} {of} of up to {steps} steps")?;
                if let Some(given) = &traces.given {
                    write!(f, " from {given}")?;
                }
                if let Some(met) = pairs.and_then(|pairs| pairs.met) {
                    write!(f, ", the premise held of {met}")?;
                }
                let faults = match traces.faults {
                    0 => String::new(),
                    n => format!(", {n} more with a planned fault"),
                };
                let fair = match (traces.prompt, traces.fair) {
                    (true, _) => ", each with a fair clock and a fair end",
                    (false, true) => ", each with a fair end",
                    (false, false) => "",
                };
                let end = format!("{faults}{fair})");
                if traces.given.is_some() {
                    return write!(f, "{end}");
                }
                write!(f, ", ")?;
                let closed_by = traces.closed_by();
                if closed_by.is_empty() {
                    return write!(f, "{lawful} from lawful worlds{end}");
                }
                let names: Vec<String> =
                    closed_by.iter().map(|law| format!("`{}`", law.rsplit('.').next().unwrap_or(law))).collect();
                write!(f, "judged only from reached worlds: no drawn one satisfies {}{end}", names.join(" and "))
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
    /// The premises that no run met of a check that passed: by their number in its text.
    pub unmet: Vec<u32>,
    /// It passed and nothing was asked: every call it traces was refused, or no premise was met.
    pub vacuous: bool,
    /// The evaluation steps of a check that was run or passed before. Those of a pass are the same with any `jobs`; what a
    /// red one takes hangs on how many runs the other threads had begun.
    pub took: Took,
    /// What broke it, of a check that draws its cases: to run that alone ([`Found::read`]). For no file, since it may hold a
    /// value that nobody is to read.
    pub case: Option<Json>,
    /// The started tasks that still waited when a test ended, and that it does not ask about. Of a property those of the
    /// first run that left any.
    pub pending: Vec<Pending>,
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
            vacuous: false,
            took: Took::default(),
            case: None,
            pending: Vec::new(),
            micros: 0,
        }
    }

    /// Whether the run that speaks for it was stopped for want of steps: then it may be right all the same. On many threads
    /// one that nobody waited for can have run out too, which [`crate::Runner::ran_out`] tells and this does not.
    pub fn ran_out(&self) -> bool {
        self.diag.as_ref().is_some_and(|d| d.limit == Some(Limit::Steps))
    }

    /// The premises that no run met.
    pub fn unmet_of(&self, prog: &Program, check: Check) -> Vec<Premise> {
        let all = premises(prog, check);
        self.unmet.iter().filter_map(|i| all.get(*i as usize).copied()).collect()
    }

    /// One word for how it ended.
    pub fn verdict(&self) -> &'static str {
        if self.vacuous { "vacuous" } else { self.status.as_str() }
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

    /// How many passed and asked nothing.
    pub fn vacuous(&self) -> usize {
        self.checks.iter().filter(|c| c.vacuous).count()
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
        let has = |shown: fn(&Evidence) -> bool| self.checks.iter().any(|check| shown(&check.evidence));
        let mut out = format!("seed {}", c.seed);
        if has(|e| matches!(e, Evidence::Sampled(_))) {
            out += &format!("; {} runs a property", c.runs);
        }
        if has(|e| matches!(e, Evidence::Traces(_))) {
            out += &format!("; {} traces of up to {} calls a law", c.traces, c.steps);
        }
        out
    }

    pub fn summary(&self) -> String {
        let vacuous = match self.vacuous() {
            0 => String::new(),
            n => format!(", {n} vacuous"),
        };
        format!(
            "{} check{}: {} passed, {} failed, {} blocked{vacuous} in {:.2}s",
            self.checks.len(),
            if self.checks.len() == 1 { "" } else { "s" },
            self.count(Status::Pass),
            self.count(Status::Fail),
            self.count(Status::Blocked),
            self.micros as f64 / 1e6
        )
    }

    /// The checks as a [`Listing`].
    pub fn human(&self, map: &SourceMap) -> String {
        let mut list = Listing::wide(self.checks.iter().map(|c| c.label.chars().count() + c.decl.len()));
        self.checks.iter().map(|c| list.line(c, map)).collect()
    }
}

/// A line for each check, under the name of its module; a failure is followed by its diagnostic, or by the check that
/// has it when the cause is the same.
#[derive(Debug)]
pub struct Listing {
    width: usize,
    module: String,
    /// The checks that were not green, by name, each with what was said of it.
    red: Vec<(String, Diag)>,
    /// Somebody tries the guesses: [`Listing::since`] says what became of each.
    keeps_guesses: bool,
}

impl Listing {
    /// For these checks.
    pub fn of(prog: &Program, checks: &[Check]) -> Listing {
        Listing::wide(checks.iter().map(|c| c.label(prog).chars().count() + prog.qualified(prog.info(c.decl())).len()))
    }

    /// For somebody who hears later which of the guesses mends what is red.
    pub fn keeping_guesses(self, keeps_guesses: bool) -> Listing {
        Listing { keeps_guesses, ..self }
    }

    /// As wide as the widest of them.
    fn wide(widths: impl Iterator<Item = usize>) -> Listing {
        let width = widths.max().unwrap_or(0).clamp(20, 90);
        Listing { width, module: String::new(), red: Vec::new(), keeps_guesses: false }
    }

    /// The next check.
    pub fn line(&mut self, c: &CheckResult, map: &SourceMap) -> String {
        let mut out = String::new();
        if c.module != self.module {
            self.module.clone_from(&c.module);
            out.push_str(&format!("  {}\n", c.module));
        }
        let what = format!("{} {}", c.decl.rsplit('.').next().unwrap_or(""), c.label);
        out.push_str(&format!(
            "    {:<7} {:<8} {:<w$}  {}\n",
            c.verdict(),
            c.kind.as_str(),
            what.trim_end(),
            c.evidence,
            w = self.width
        ));
        let Some(mut d) = c.diag.clone() else { return out };
        if self.keeps_guesses {
            d.take_guess();
        }
        if let Some((first, _)) = self.red.iter().find(|(_, first)| d.has_the_cause_of(first)) {
            out.push_str(&format!("        {}: as {first}\n", d.code));
        } else {
            out.extend(d.human(map).lines().map(|line| format!("        {line}\n")));
        }
        self.red.push((c.name.clone(), d));
        out
    }

    /// What there is to say of the check `name` before its line, which comes next and has its verdict.
    pub fn broke(name: &str, broke: &Broke) -> String {
        let Broke { on, calls, .. } = broke;
        let calls = calls.map(|n| format!(", {n} call{}", if n == 1 { "" } else { "s" })).unwrap_or_default();
        format!("  red: {name} on {on}{calls}. A smaller case is looked for, and the report of the check follows.\n")
    }

    /// What is known of the checks since their lines were written: of each that says more than it did, what that is.
    pub fn since(&self, checks: &[CheckResult], map: &SourceMap) -> String {
        let mut out = String::new();
        for c in checks {
            let said = self.red.iter().find(|(name, _)| *name == c.name);
            let more = said.zip(c.diag.as_ref()).map(|((_, said), now)| now.human_since(said, map)).unwrap_or_default();
            if !more.is_empty() {
                out.push_str(&format!("  {}\n", c.name));
                out.extend(more.lines().map(|line| format!("  {line}\n")));
            }
        }
        out
    }
}
