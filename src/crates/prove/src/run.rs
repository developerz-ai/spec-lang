//! Everything a program claims, one declaration after the other: worked out as terms, asked of the search, held against
//! runs.
//!
//! **What "proven" takes**: the kernel accepted a certificate (`solve::solve`), no run of the audit differs from the
//! terms, at least one came to the claim, and none broke it.

use crate::audit::{self, Audit, Auditor, Past, Seen};
use crate::claim::{Claim, End, Kind, Owed};
use crate::draw::{self, Decl};
use crate::encode::{Encoder, Entry, Gone, NotSeen};
use crate::rests::{self, Rest};
use crate::solve::{Asked, Case, Found, Stop, Why, solve};
use crate::unasked::{self, Unasked};
use crate::{copies, stops};
use spec_lang_diag::Diag;
use spec_lang_ir::{DeclRef, Mentions, Program, mentions};
use spec_lang_ir::{FnId, RuleId, RuleKind};
use spec_lang_lir::eval::{self, Call, Halt, Heard, Machine};
use spec_lang_lir::facts::{Callee, Facts};
use spec_lang_lir::{Body, Lir};
use spec_lang_proof::{Fault, TermId};
use spec_lang_syntax::Span;
use spec_lang_world::outcome::Weight;
use spec_lang_world::parallel::{RunResult, Tally, decide};
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Steps of the search, for each question and each round of it. A declaration as a whole ends after [`LOOKS`] times
    /// as many looks.
    pub steps: u32,
    /// Runs each declaration is held against.
    pub runs: u32,
    pub seed: u64,
    /// Threads. No answer depends on it.
    pub jobs: usize,
    /// Whether a run that a promise of another declaration stops is held against the ruling on it (`stops.rs`). For the
    /// toolchain's own tests: it goes by the place in the text, which may stand for more than one claim, so what it says
    /// may be no defect.
    pub stops: bool,
}

/// How many looks a declaration has for each step of [`Options::steps`]: once for the search, once for the audit. A look
/// is a term that is looked at, or a step of a run. So `prove` ends, on every machine after the same claim.
pub const LOOKS: u64 = 5_000;
/// The part of them that one claim may use, so that a hard one leaves enough for those behind it.
pub(crate) const SHARE: u64 = 8;

impl Options {
    /// `; --budget 8000 gives twice as many`, for what ended before an answer. Nothing where no budget is twice as large.
    pub(crate) fn hint(&self) -> String {
        self.steps.checked_mul(2).map_or(String::new(), |n| format!("; `--budget {n}` gives twice as many"))
    }
}

impl Default for Options {
    fn default() -> Options {
        Options { steps: 4_000, runs: 100, seed: 0, jobs: 1, stops: false }
    }
}

/// What is known of a claim.
#[derive(Clone, Debug)]
pub enum Level {
    /// The kernel accepted a certificate of `steps` steps. `never`: of this, that no run comes here.
    Proven { steps: usize, never: bool },
    /// A run breaks it.
    Refuted(Counter),
    /// Neither, and what was missing.
    Unknown { why: String, counter: Option<Counter> },
}

impl Level {
    pub fn as_str(&self) -> &'static str {
        match self {
            Level::Proven { .. } => "proven",
            Level::Refuted(_) => "refuted",
            Level::Unknown { .. } => "unknown",
        }
    }
}

/// A run that breaks a claim, the smallest that was found.
#[derive(Clone, Debug)]
pub struct Counter {
    pub call: String,
    /// The states that are not as the program starts with them.
    pub world: Vec<(String, String)>,
    pub says: String,
    /// Calls the tests of the program make that get past the claim, of those that were kept (`eval::Heard`).
    pub own: usize,
}

/// Who can call a declaration, and so make a call that breaks it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Caller {
    /// Whoever uses the program, by this door: a trigger or an app.
    User(String),
    /// Code only: it is `pub`, and nothing opens it to the outside.
    Code,
    /// The code of its own module.
    #[default]
    Module,
}

impl Caller {
    fn of(prog: &Program, d: DeclRef) -> Caller {
        match prog.door(d) {
            Some(door) => Caller::User(door),
            None if prog.info(d).is_pub => Caller::Code,
            None => Caller::Module,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Caller::User(_) => "user",
            Caller::Code => "code",
            Caller::Module => "module",
        }
    }
}

/// One claim, and what was found out.
#[derive(Clone, Debug)]
pub struct Ruling {
    pub key: String,
    pub kind: Kind,
    pub span: Span,
    pub level: Level,
    /// Runs of the audit that came to it.
    pub reached: u32,
    /// Of a proof the promises it leans on that are not proven themselves, and the holes that a run may come to first.
    pub rests: BTreeSet<Rest>,
    /// Where the ruling is on the copy of a `fn`: `over the rows that `mine` may read`.
    pub over: Option<String>,
    /// Of a proof that a row is there: a call by who may not write it is refused all the same, and nothing shows that none is.
    pub denied: bool,
    /// Facts that its proof leans on and that no run was held against, by the place of the code that says them: the kernel took
    /// them as they are, and nothing was held against them.
    pub(crate) untested: BTreeSet<Past>,
    pub(crate) end: End,
    /// What its proof leans on of what others answer for, and of the claims before it.
    pub(crate) leans: Vec<Owed>,
}

impl Ruling {
    /// The places of the code that says what the proof leans on and no run tested.
    pub fn untested(&self) -> impl Iterator<Item = Span> {
        audit::spans(self.untested.iter().filter(|_| matches!(self.level, Level::Proven { .. })))
    }

    /// Of one that is neither proven nor broken: the runs on which it held.
    pub fn sampled(&self) -> Option<u32> {
        (matches!(self.level, Level::Unknown { counter: None, .. }) && self.reached > 0).then_some(self.reached)
    }
}

/// A claim with a proof that a run breaks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unsound {
    pub claim: String,
    /// `a run`, or whose.
    pub by: String,
}

/// Everything of one declaration.
#[derive(Clone, Debug)]
pub struct Report {
    pub decl: Decl,
    pub name: String,
    pub caller: Caller,
    pub span: Span,
    pub claims: Vec<Ruling>,
    /// Pieces nothing was said about; claims in them are not listed.
    pub not_seen: Vec<NotSeen>,
    /// What others owe it, and nobody rules on them: a run may be stopped there.
    pub(crate) unasked: Vec<Unasked>,
    pub audit: Audit,
    /// Claims with a certificate that a run breaks all the same. None of them is proven.
    pub unsound: Vec<Unsound>,
    /// Claims whose certificate the kernel did not take, each with the reason.
    pub refused: Vec<String>,
    /// By the clock: for a person, never for a file.
    pub took: Duration,
}

impl Report {
    /// Everything of it that nobody ruled on: pieces of its text, and what is owed to it where nobody answers for that.
    pub fn open(&self) -> impl Iterator<Item = &NotSeen> {
        self.not_seen.iter().chain(self.unasked.iter().filter(|u| !u.is_listed).map(|u| &u.piece))
    }

    pub fn count(&self, level: &str) -> usize {
        self.claims.iter().filter(|c| c.level.as_str() == level).count()
    }

    /// Who can make the call that breaks a claim, and whether the program's own tests ever came near it.
    pub fn who(&self, broken: &Counter) -> String {
        let who = match &self.caller {
            Caller::User(door) => format!("a user can make this call: {door} lets them"),
            Caller::Code => {
                "no user can make this call, the next code that calls it can: it is `pub`, and no `@on` or \
                             app opens it"
                    .into()
            }
            Caller::Module => "only code of its module can make this call".into(),
        };
        match broken.own {
            0 => who,
            1 => format!("{who}; 1 call of the program's tests gets past here"),
            n => format!("{who}; {n} calls of the program's tests get past here"),
        }
    }

    /// The defects of this toolchain that showed, and the promises a run breaks.
    pub fn errors(&self) -> Vec<Diag> {
        let mut out = Vec::new();
        for w in &self.audit.wrong {
            let says = format!("the terms of `{}` are not what it does, so nothing of it is proven: {w}", self.name);
            out.push(Diag::error("E-PROVE-AUDIT", self.span, says).with_decl(self.name.clone()));
        }
        for Unsound { claim, by } in &self.unsound {
            let says = format!("`{claim}` has a proof that the kernel accepted, and {by} breaks it");
            out.push(Diag::error("E-PROVE-UNSOUND", self.span, says).with_decl(self.name.clone()));
        }
        for c in &self.claims {
            if let (Level::Refuted(counter), true) = (&c.level, c.kind.promised()) {
                let mut d = Diag::error(c.kind.code(), c.span, counter.says.clone()).with_decl(self.name.clone());
                d.input = Some(counter.call.clone());
                for (state, value) in &counter.world {
                    d = d.with_note(format!("with {state} = {value}"));
                }
                d = d.with_note(self.who(counter));
                out.push(d);
            }
        }
        out
    }
}

#[derive(Default)]
struct Reports(Vec<Report>);

impl Tally for Reports {
    fn add(&mut self, later: Reports) {
        self.0.extend(later.0);
    }
}

/// Every function and rule of the program, functions first, each in the order written, an instance of a generic one behind
/// them, and a generic one itself only when it has none. Not those of a library, nor what the LIR adds.
pub fn declarations(prog: &Program, lir: &Lir) -> Vec<Decl> {
    let own = |d: Decl| written(prog, lir, d).is_some_and(|d| prog.module(prog.info(d).module).library.is_none());
    let fns = (0..).map(FnId).take(lir.fns.len()).map(Decl::Fn);
    let rules = (0..).map(RuleId).take(lir.rules.len()).map(Decl::Rule);
    let all: Vec<Decl> = fns.chain(rules).filter(|d| own(*d)).collect();
    let is_template = |d: &Decl| matches!(d.body(lir), Body::Template);
    let made: BTreeSet<DeclRef> =
        all.iter().filter(|d| !is_template(d)).filter_map(|d| written(prog, lir, *d)).collect();
    all.into_iter().filter(|d| !is_template(d) || written(prog, lir, *d).is_some_and(|d| !made.contains(&d))).collect()
}

/// The declaration in the text: of an instance the generic one, of what the LIR adds none.
pub fn written(prog: &Program, lir: &Lir, d: Decl) -> Option<DeclRef> {
    // From these on, an id of the LIR and one of the program are of different things.
    let (first_fn, first_rule) = (prog.core.ids.first_fn, prog.core.ids.first_rule);
    match d {
        Decl::Fn(f) if f < first_fn => Some(DeclRef::Fn(f)),
        Decl::Rule(r) => (r < first_rule).then_some(DeclRef::Rule(r)),
        Decl::Fn(f) => {
            let (generic, _) = lir.func(f).info.qualified.split_once('[')?;
            let mut own = (0..first_fn.0).map(FnId);
            own.find(|f| prog.qualified(&prog.func(*f).info) == generic).map(DeclRef::Fn)
        }
    }
}

/// The body that is not where the declaration is: the LIR has it in a rule of its own, and no claim of it is asked for.
fn elsewhere(prog: &Program, d: DeclRef) -> Option<&'static str> {
    let DeclRef::Rule(r) = d else { return None };
    (prog.rule(r).kind == RuleKind::Task).then_some("the body of a `task`")
}

/// A body that nothing here follows, and what it is: whoever leans on the declaration leans on that.
pub(crate) fn hidden_body(b: &Body) -> Option<(&'static str, &'static str)> {
    match b {
        Body::Expr(_) => None,
        Body::Machine(_) => Some(("stated", "a `machine` body")),
        Body::Extern(_) => Some(("assumed", "a foreign body")),
        Body::Template => Some(("stated", "a generic declaration that nothing calls, so nobody says of which types")),
    }
}

pub use crate::unasked::arms;

/// Rules on every claim of these declarations.
pub fn prove(prog: &Program, lir: &Lir, decls: &[Decl], options: Options) -> Result<Vec<Report>, Diag> {
    // What stops here stops every run of the program.
    if let Err(halt) = Machine::new(lir) {
        return Err(match halt {
            Halt::Fatal(d) | Halt::Check(d) | Halt::Blocked(d) => *d,
            Halt::Fail(f) => Diag::load(format!("the program does not start: it fails with {}", f.name)),
            Halt::Pass(_) | Halt::Open => Diag::load("the program does not start"),
        });
    }
    let facts = Facts::of(lir);
    let decls: Vec<Decl> = decls.iter().copied().chain(copies::of(lir, decls)).collect();
    let texts: Vec<Written> = decls.iter().map(|d| Written::of(prog, lir, &facts, *d)).collect();
    let n = u32::try_from(decls.len()).unwrap_or(u32::MAX);
    let one = |heard: &mut Heard<'_>, i: u32| {
        let i = i as usize;
        let who = match decls[i] {
            Decl::Fn(f) => eval::Callee::Fn(f),
            Decl::Rule(r) => eval::Callee::Rule(r),
        };
        // The tests call a copy with what somebody may read, and not with who that is.
        let heard = if decls[i].copy_of(lir).is_some() { &[] } else { heard.calls(who) };
        let done = Reports(vec![report((lir, &facts), decls[i], &texts[i], heard, options)]);
        RunResult::<(), Reports> { tally: done, failure: None, record: None }
    };
    let mut reports = decide(n, options.jobs.max(1), |()| Weight::Failed, || Heard::of(lir), one).tally.0;
    let (own, copied) = reports.drain(..).partition(|r| r.decl.copy_of(lir).is_none());
    reports = own;
    copies::join(lir, &facts, &mut reports, copied);
    if options.stops {
        stops::hold(lir, &facts, &mut reports);
    }
    let behind = unasked::behind(prog, lir, &facts, &reports);
    for owes in unasked::all(prog, lir, &facts).into_iter().chain(behind) {
        if let Some(r) = reports.iter_mut().find(|r| r.decl == owes.of)
            && !r.unasked.iter().any(|u| u.is_as(&owes))
        {
            r.unasked.push(owes);
        }
    }
    rests::settle(lir, &mut reports);
    Ok(reports)
}

/// What the text of a declaration says beside its LIR.
#[derive(Default)]
struct Written {
    mentions: Mentions,
    elsewhere: Option<&'static str>,
    caller: Caller,
    /// Whether a call of it may call it again, also through a function that it is given.
    comes_back: bool,
}

impl Written {
    fn of(prog: &Program, lir: &Lir, facts: &Facts, d: Decl) -> Written {
        let comes_back = facts.is_recursive(match d {
            Decl::Fn(f) => Callee::Fn(f),
            Decl::Rule(r) => Callee::Rule(r),
        });
        let Some(d) = written(prog, lir, d.origin(lir)) else { return Written { comes_back, ..Written::default() } };
        Written { mentions: mentions(prog, d), elsewhere: elsewhere(prog, d), caller: Caller::of(prog, d), comes_back }
    }
}

fn report<'l>(
    (lir, facts): (&'l Lir, &'l Facts),
    decl: Decl,
    text: &'l Written,
    heard: &[Call<'l>],
    options: Options,
) -> Report {
    let from = Instant::now();
    let info = decl.origin(lir).info(lir);
    let mut report = Report {
        decl,
        name: info.qualified.clone(),
        caller: text.caller.clone(),
        span: info.span,
        claims: Vec::new(),
        not_seen: Vec::new(),
        unasked: Vec::new(),
        audit: Audit::default(),
        unsound: Vec::new(),
        refused: Vec::new(),
        took: Duration::ZERO,
    };
    if let Some(what) = text.elsewhere {
        report.not_seen.push(NotSeen { span: Some(info.span), what: what.into() });
        if matches!(decl, Decl::Rule(r) if lir.rule(r).kind == RuleKind::Task) {
            return report;
        }
    }
    if let Body::Template = decl.body(lir) {
        let what = hidden_body(decl.body(lir)).map(|(_, what)| what.to_string()).unwrap_or_default();
        report.not_seen.push(NotSeen { span: Some(info.span), what });
        return report;
    }
    let (Ok(at), Some(mut enc)) = (Machine::new(lir), Encoder::new(lir, facts, &info.qualified)) else {
        report.not_seen.push(NotSeen { span: Some(info.span), what: "a program that does not start".into() });
        return report;
    };
    let ended = match decl {
        Decl::Fn(f) => enc.function(f),
        Decl::Rule(r) => enc.rule(r),
    };
    let (inputs, outcome) = match ended {
        Ok((inputs, outcome)) => (inputs, Some(outcome)),
        Err(gone) => {
            let (span, what) = match gone {
                Gone::Lost { span, what } => (span.or(Some(info.span)), what),
                Gone::Fault(Fault::TooMany) => (Some(info.span), "a body too large to be written as terms".into()),
                Gone::Fault(f) => (Some(info.span), format!("a term that could not be made: {f:?}")),
            };
            enc.hide(span, || what.clone());
            enc.not_seen.push(NotSeen { span, what });
            (enc.inputs.clone(), None)
        }
    };
    if let Err(gone) = enc.forget_states(outcome.as_ref()) {
        enc.not_seen.push(NotSeen { span: Some(info.span), what: format!("a term that could not be read: {gone:?}") });
    }
    let claims: Vec<(usize, Claim)> = (0..)
        .zip(&enc.log)
        .filter_map(|(n, e)| if let Entry::Claim(c) = e { Some((n, c.clone())) } else { None })
        .collect();
    let looks = u64::from(options.steps) * LOOKS;
    let mut left = looks;
    let mut found: BTreeMap<usize, Result<Found, Fault>> = BTreeMap::new();
    let mut uses: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for &(n, ref c) in &claims {
        let share = left.min(looks / SHARE);
        let mut own = share;
        found.insert(n, asked(&mut enc, (n, c), options.steps, &mut own, uses.entry(n).or_default()));
        left -= share - own;
    }
    let proved = found.iter().filter(|(_, f)| matches!(f, Ok(Found::Proved { goal: true, .. }))).map(|(&n, _)| n);
    let proved: BTreeSet<usize> = proved.collect();
    let cases =
        found.values().filter_map(|f| if let Ok(Found::Open(stop)) = f { Some(stop.case.clone()) } else { None });
    let cases: Vec<Case> = cases.filter(|case| !case.is_empty()).collect();
    let outcome = outcome.as_ref();
    let mut auditor = Auditor::new(&mut enc, &at, decl, (&inputs, outcome), looks);
    auditor.comes_back = text.comes_back;
    let (audit, seen) = auditor.run((&text.mentions, heard), &proved, &cases, options);
    let log = std::mem::take(&mut enc.log);
    for (n, entry) in log.iter().enumerate() {
        let (Entry::Claim(c), Some(found)) = (entry, found.remove(&n)) else { continue };
        let seen = seen.get(&n).cloned().unwrap_or_default();
        match (&found, &seen.broken) {
            (Ok(Found::Proved { .. }), Some(broken)) if !broken.unseen => {
                report.unsound.push(Unsound { claim: c.key.clone(), by: "a run".into() })
            }
            (Ok(Found::Open(Stop { why: Why::Refused(f), .. })), _) => report.refused.push(format!("{}: {f}", c.key)),
            _ => {}
        }
        if matches!(found, Ok(Found::Open(Stop { why: Why::Looks, .. }))) && seen.broken.is_none() {
            let what = format!(
                "`{}`: the looks are used up, {looks} for a declaration and {} for a claim{}",
                c.key,
                looks / SHARE,
                options.hint()
            );
            report.not_seen.push(NotSeen { span: Some(c.span), what });
            continue;
        }
        let level = level(&enc, &at, (decl, &text.caller), &audit, c, found, &seen);
        let denied = c.kind == Kind::Key && matches!(level, Level::Proven { .. }) && audit.refuses.contains(&c.span);
        let uses = uses.remove(&n).unwrap_or_default();
        let untested = if let Level::Proven { .. } = level {
            audit::untested(&log, uses.iter().copied(), &audit.tried)
        } else {
            BTreeSet::new()
        };
        let leans = uses.iter().filter_map(|&n| match &log[n] {
            Entry::Fact { owed, .. } => owed.clone(),
            Entry::Claim(c) => c.kind.promised().then(|| Owed { at: Some(c.span), end: c.end.clone() }),
        });
        let leans = leans.collect();
        let holes = enc.holes.iter().filter(|(at, _)| *at <= n && matches!(level, Level::Proven { .. }));
        let rests = holes
            .map(|(_, hole)| Rest { claim: hole.clone(), level: "stated", why: "a hole".into(), call: None })
            .collect();
        report.claims.push(Ruling {
            key: c.key.clone(),
            kind: c.kind,
            span: c.span,
            level,
            reached: seen.reached,
            rests,
            over: None,
            denied,
            end: c.end.clone(),
            untested,
            leans,
        });
    }
    contradicted(&mut report, &log, &audit.one_of);
    report.audit = audit;
    report.not_seen.extend(enc.not_seen);
    report.took = from.elapsed();
    report
}

/// A run was stopped by one of these claims: if each has a proof, one of the proofs is wrong, and none counts. One without
/// a ruling, for the looks were used up on it, may be what stopped the run.
fn contradicted(report: &mut Report, log: &[Entry], one_of: &BTreeSet<Vec<usize>>) {
    for of in one_of {
        let keys: Vec<&str> = of
            .iter()
            .filter_map(|&n| if let Entry::Claim(c) = &log[n] { Some(c.key.as_str()) } else { None })
            .collect();
        let mut rulings: Vec<&mut Ruling> =
            report.claims.iter_mut().filter(|r| keys.contains(&r.key.as_str())).collect();
        if rulings.len() == of.len() && rulings.iter().all(|r| matches!(r.level, Level::Proven { .. })) {
            for r in &mut rulings {
                r.level = Level::Unknown { why: "a run is stopped here or at a claim like it".into(), counter: None };
                report.unsound.push(Unsound { claim: r.key.clone(), by: "a run".into() });
            }
        }
    }
}

/// What the search, the audit and the runs say together.
fn level<'l>(
    enc: &Encoder<'l>,
    at: &Machine<'l>,
    (decl, caller): (Decl, &Caller),
    audit: &Audit,
    c: &Claim,
    found: Result<Found, Fault>,
    seen: &Seen<'l>,
) -> Level {
    let unknown = |why: &str, counter| Level::Unknown { why: why.to_string(), counter };
    if let Some(broken) = &seen.broken {
        let run = Counter {
            call: draw::call(at.lir, decl, &broken.start),
            world: draw::world(at, &broken.start),
            says: copies::plain(at.lir, &broken.says),
            own: seen.own,
        };
        return if !broken.from_the_start {
            unknown("a run breaks it from a world that no call may ever lead to", Some(run))
        } else if *caller == Caller::Module {
            unknown("a call breaks it that the program may never make: it is private", Some(run))
        } else {
            Level::Refuted(run)
        };
    }
    match found {
        Ok(Found::Proved { .. }) if !audit.wrong.is_empty() => unknown("its terms are not what the program does", None),
        // Whatever follows from a condition that nothing meets says nothing.
        Ok(Found::Proved { .. }) if audit.runs > 0 && audit.entered == 0 => {
            unknown("proved, but no run that was tried meets its `@pre`", None)
        }
        // A run at the claim is what may break it, and shows that what is known there holds together. That none comes
        // is held against every run.
        Ok(Found::Proved { goal, .. }) if audit.runs == 0 || (goal && seen.reached == 0) => {
            unknown("proved, but no drawn run came here to try it on", None)
        }
        Ok(Found::Proved { goal, steps, .. }) => Level::Proven { steps, never: !goal },
        Ok(Found::Open(Stop { why, .. })) => unknown(&missing(enc, &[c.path, c.goal], why), None),
        Err(f) => unknown(&format!("a term that could not be made: {f:?}"), None),
    }
}

/// Asks whether a claim follows from what is known when a run comes to it. `uses`: the entries of the log that its proof
/// used.
fn asked(
    enc: &mut Encoder<'_>,
    (at, c): (usize, &Claim),
    steps: u32,
    looks: &mut u64,
    uses: &mut Vec<usize>,
) -> Result<Found, Fault> {
    if *looks == 0 {
        return Ok(Found::Open(Why::Looks.into()));
    }
    let (known, entries): (Vec<TermId>, Vec<usize>) =
        enc.known_at(at, matches!(c.kind, Kind::Fits | Kind::Room))?.into_iter().unzip();
    let goal = enc.terms.implies(c.path, c.goal)?;
    let found = solve(&Asked { bank: &enc.terms.bank, known: &known, goal }, steps, looks);
    if let Found::Proved { known: used, .. } = &found {
        uses.extend(used.iter().map(|&n| entries[n]));
    }
    Ok(found)
}

/// What a proof would have needed, as far as it shows.
pub(crate) fn missing(enc: &Encoder<'_>, of: &[TermId], why: Why) -> String {
    let opaque = enc.opaque(of);
    let of = if opaque.is_empty() { String::new() } else { format!(": nothing is known of {}", opaque.join(", ")) };
    match why {
        Why::Stuck => format!("it does not follow from what is known{of}"),
        Why::Steps | Why::Looks => format!("the search ended before an answer{of}"),
        Why::Large => "the search found a proof larger than the kernel reads".into(),
        Why::Refused(f) => format!("the search found a proof the kernel does not take: {f}"),
    }
}
