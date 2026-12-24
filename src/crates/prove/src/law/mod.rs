//! Laws: what holds of every trace there is.
//!
//! **What is shown.** `t.states.all(p)`, by induction: `p` holds in the world the program starts with, and every step of
//! every rule that a trace, or a call before it, can make leads from a world where `p` holds to one where it does. The
//! worlds a trace may start from beside those are the ones the laws of the program allow (`Law::starts_under`), and `p` is
//! one of these laws. A law that fails in a world does not rule it out, so each of them has to give an answer in every
//! world, too. `t.steps.all(q)`: `q` holds of every step of every traced rule from every allowed world.
//!
//! **What a law may lean on.** The other laws that say where its traces start, as long as they are kept too, by the same
//! rules: all of them are shown together. One that is not is dropped, and what leaned on it is asked again.
//!
//! | File | Does |
//! |---|---|
//! | `mod.rs` | which steps a law needs, and what follows from their answers |
//! | `stage.rs` | one place, the terms of it and of the laws there, and the questions about it |
//! | `judge.rs` | what the evaluator says of a law |
//! | `trial.rs` | runs: the terms held against the evaluator, and a step that breaks a law |
//! | `bounded.rs` | every trace of a small world, up to a length |
//! | `values.rs` | every value of a type that has few |

mod bounded;
mod ends;
mod judge;
mod stage;
mod trial;
mod values;

pub use bounded::{Bound, Searched, search};

use crate::encode::law::{Each, parts};
use crate::run::{Options, Report};
use ends::Ends;
use spec_lang_diag::Diag;
use spec_lang_ir::{DeclRef, LawId, Mentions, Program, RuleId, mentions};
use spec_lang_lir::facts::Facts;
use spec_lang_lir::{Law, Lir};
use spec_lang_syntax::Span;
use spec_lang_world::outcome::Weight;
use spec_lang_world::parallel::{RunResult, Tally, decide};
use stage::{Answer, Asked, Looked, Stage};
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

/// How a law was shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    /// It holds at the start, and each step keeps it.
    Induction,
    /// It holds of each step from any world the laws allow.
    Steps,
    /// It is over values, and holds of all of them.
    Values,
}

impl By {
    pub fn as_str(self) -> &'static str {
        match self {
            By::Induction => "induction",
            By::Steps => "steps",
            By::Values => "values",
        }
    }
}

/// What is known of a law.
#[derive(Clone, Debug)]
pub enum Standing {
    /// The kernel accepted a certificate for each part, of so many steps together. `leans`: other laws that were shown
    /// with it, and without which it is not.
    Proven { by: By, steps: usize, leans: Vec<String> },
    /// A run breaks it.
    Refuted(Break),
    /// Every trace of a small world up to a length was run, and it held. `why` and `open`: what a proof was missing.
    Bounded { bound: Bound, why: String, open: Vec<Open> },
    /// Neither: what was missing, and where.
    Unknown { why: String, open: Vec<Open> },
}

impl Standing {
    pub fn as_str(&self) -> &'static str {
        match self {
            Standing::Proven { .. } => "proven",
            Standing::Refuted(_) => "refuted",
            Standing::Bounded { .. } => "bounded",
            Standing::Unknown { .. } => "unknown",
        }
    }
}

/// A run that breaks a law, the smallest that was found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Break {
    /// The calls after which it is false, one after the other; without one it is false before any.
    pub calls: Vec<String>,
    /// It fails there, and says neither yes nor no.
    pub fails: bool,
    /// The states before them that are not as the program starts with them.
    pub world: Vec<(String, String)>,
    /// The values of the law's other parameters.
    pub with: Vec<(String, String)>,
    /// Whether calls led to that world. If not, the laws allow it, and nobody has seen one that leads there.
    pub reached: bool,
}

/// Where something about a law stays open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Where {
    /// The world the program starts with.
    Start,
    /// Any world the laws allow.
    World,
    /// A step of this rule.
    Step(String),
    /// A law over values has no place.
    Values,
}

/// A place of which it does not follow that the law holds there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Open {
    pub at: Where,
    /// How the step ends where it is open.
    pub ways: Vec<String>,
    pub why: String,
    /// It follows from these laws, which are not shown to be kept themselves: what makes one of them so makes this so.
    pub without: Vec<String>,
}

/// A law, and what was found out.
#[derive(Clone, Debug)]
pub struct LawReport {
    pub law: LawId,
    pub name: String,
    pub span: Span,
    pub standing: Standing,
    /// The rules whose steps were asked about.
    pub rules: Vec<String>,
    /// Runs in which it was asked where it may have broken, and held.
    pub held: u32,
    /// Defects of this toolchain that showed: nothing the law needs is proven then.
    pub wrong: Vec<String>,
    /// Certificates the kernel did not take, each with the reason.
    pub refused: Vec<String>,
    /// It has a proof, and a run breaks it.
    pub unsound: bool,
    /// By the clock: for a person, never for a file.
    pub took: Duration,
}

impl LawReport {
    /// The defects of this toolchain that showed, and the law when a run breaks it.
    pub fn errors(&self) -> Vec<Diag> {
        let error = |code, says: String| Diag::error(code, self.span, says).with_decl(self.name.clone());
        let mut out: Vec<Diag> = Vec::new();
        for w in &self.wrong {
            out.push(error("E-PROVE-AUDIT", format!("the terms of `{}` are not what it says: {w}", self.name)));
        }
        if self.unsound {
            let says = format!("`{}` has a proof that the kernel accepted, and a run breaks it", self.name);
            out.push(error("E-PROVE-UNSOUND", says));
        }
        if let Standing::Refuted(b) = &self.standing {
            let mut d = error("F-LAW", format!("law `{}` {}", self.name, b.says()));
            for (name, value) in b.with.iter().chain(&b.world) {
                d = d.with_note(format!("with {name} = {value}"));
            }
            out.push(d.with_note(b.start()));
        }
        out
    }
}

impl Break {
    /// `is false after hold(1), buy(1)`.
    pub fn says(&self) -> String {
        let what = if self.fails { "fails" } else { "is false" };
        let at =
            if self.calls.is_empty() { "before any call".into() } else { format!("after {}", self.calls.join(", ")) };
        format!("{what} {at}")
    }

    /// What there is to say of the world it starts from.
    pub fn start(&self) -> String {
        if self.reached {
            "calls lead to this world".into()
        } else {
            "every law allows this world, and no call was seen to lead there: either a rule does, or a law that rules it \
             out is missing"
                .into()
        }
    }
}

/// What a law needs shown.
#[derive(Debug)]
struct Needs {
    law: LawId,
    by: By,
    /// The laws over states that say where its traces start, itself among them when it is one.
    together: BTreeSet<LawId>,
    /// The rules that make the worlds: those traced, and those that a caller may have called before.
    rules: BTreeSet<RuleId>,
    /// Asked of each step of these.
    traced: BTreeSet<RuleId>,
    /// It says something of states, and nothing says so of a start: it has to follow from the other laws.
    of_any_world: bool,
}

/// What a law needs, or why it is not looked into.
fn needs(lir: &Lir, l: LawId) -> Result<Needs, String> {
    let law = lir.law(l);
    let nothing = |by| Needs {
        law: l,
        by,
        together: BTreeSet::new(),
        rules: BTreeSet::new(),
        traced: BTreeSet::new(),
        of_any_world: false,
    };
    if law.trace.is_none() {
        return Ok(nothing(By::Values));
    }
    let Some(parts) = parts(law) else {
        let what = if law.beside.is_some() { "a law over two traces" } else { "a law of a trace as a whole" };
        return Err(format!("{what}: only what is asked of each state or each step is shown"));
    };
    if !law.given.is_empty() {
        return Err("a law whose traces start from its `@given`".into());
    }
    // A timer that fires is a call of its rule: one more kind of step. The time that passes before it is no state.
    let steps: BTreeSet<RuleId> = law.traced.iter().chain(&law.fires).copied().collect();
    if law.crash || !law.deadlines.is_empty() || law.caused.iter().any(|r| !steps.contains(r)) {
        return Err("a trace in which something happens that nobody calls".into());
    }
    // What a call leaves behind runs before a trace starts, too.
    if lir.kernel.as_ref().is_some_and(|k| !k.waits.is_empty() || !k.runs.is_empty()) {
        return Err("a program in which something waits".into());
    }
    if !lir.devices.is_empty() {
        return Err("a program with a device, which changes what can be read between two calls".into());
    }
    let of_states = parts.iter().any(|(each, _)| *each == Each::States);
    let of_steps = parts.iter().any(|(each, _)| *each == Each::Steps);
    let together: BTreeSet<LawId> = law.starts_under.iter().copied().collect();
    let inductive = together.contains(&l);
    Ok(Needs {
        by: if inductive { By::Induction } else { By::Steps },
        together,
        rules: law.start_rules.iter().chain(&steps).copied().collect(),
        traced: if of_steps { steps } else { BTreeSet::new() },
        of_any_world: of_states && !inductive,
        ..nothing(By::Steps)
    })
}

/// Everything that was found out about the places that were looked at.
#[derive(Default)]
struct Known {
    answers: BTreeMap<(Stage, LawId), Vec<Answer>>,
    looked: BTreeMap<Stage, Looked>,
}

impl Tally for Known {
    fn add(&mut self, later: Known) {
        for (of, answers) in later.answers {
            self.answers.entry(of).or_default().extend(answers);
        }
        for (stage, looked) in later.looked {
            self.looked.entry(stage).or_default().add(looked);
        }
    }
}

impl Known {
    /// What is known of a law at a place where `under` are known to hold.
    fn of(&self, stage: Stage, l: LawId, under: &BTreeSet<LawId>) -> Option<&Answer> {
        let all = self.answers.get(&(stage, l))?;
        // A proof stands as long as what it leans on does. What does not follow from more does not follow from less; but
        // a search that ran out is asked again.
        let proof = all.iter().find(|a| a.proof.as_ref().is_ok_and(|p| p.leans.is_subset(under)));
        proof.or_else(|| {
            all.iter()
                .find(|a| a.proof.is_err() && if a.ran_out { *under == a.under } else { under.is_subset(&a.under) })
        })
    }

    /// The laws beside `under` with which it was shown there, the fewest.
    fn wanted(&self, stage: Stage, l: LawId, under: &BTreeSet<LawId>) -> BTreeSet<LawId> {
        let all = self.answers.get(&(stage, l)).into_iter().flatten();
        let proofs = all.filter_map(|a| a.proof.as_ref().ok()).map(|p| p.leans.difference(under).copied().collect());
        proofs.min_by_key(BTreeSet::len).unwrap_or_default()
    }
}

/// One law on its way.
struct Way {
    needs: Needs,
    /// The laws it may lean on, itself among them when it is one of states.
    under: BTreeSet<LawId>,
}

impl Way {
    /// Every place that decides about `l` for this law.
    fn places(&self, l: LawId) -> Vec<Stage> {
        let mut out = Vec::new();
        if self.needs.by == By::Values {
            return vec![Stage::Values];
        }
        if self.needs.together.contains(&l) {
            out.extend([Stage::Start, Stage::Answers]);
            out.extend(self.needs.rules.iter().map(|r| Stage::Step(*r)));
        }
        if l == self.needs.law {
            out.extend(self.needs.traced.iter().map(|r| Stage::Step(*r)));
            if self.needs.of_any_world {
                out.push(Stage::World);
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// The laws that are known at a place where `l` is asked.
    fn under(&self, known: &Known, stage: Stage, l: LawId) -> BTreeSet<LawId> {
        if stage != Stage::Answers {
            return self.under.clone();
        }
        let mut others = self.under.clone();
        others.remove(&l);
        // Two that each count on the other to have an answer may fail together. So there is a first one that counts on
        // none, and each counts on those before it.
        let settled = self.settled(known);
        let counts_on_others = known.of(stage, l, &others).is_some_and(|a| a.proof.is_ok());
        if counts_on_others || settled.contains(&l) { settled } else { others }
    }

    /// The laws that have an answer in every world a trace may start from, one after the other.
    fn settled(&self, known: &Known) -> BTreeSet<LawId> {
        let mut out = BTreeSet::new();
        loop {
            let next =
                |l: &&LawId| !out.contains(*l) && known.of(Stage::Answers, **l, &out).is_some_and(|a| a.proof.is_ok());
            let Some(&l) = self.under.iter().find(next) else { return out };
            out.insert(l);
        }
    }

    /// The laws that have to be shown: this one, and those it may lean on.
    fn laws(&self) -> BTreeSet<LawId> {
        self.under.iter().copied().chain([self.needs.law]).collect()
    }
}

/// Every law of the program itself, in the order written.
pub fn laws(prog: &Program, lir: &Lir) -> Vec<LawId> {
    let own = |l: &LawId| prog.module(prog.law(*l).info.module).library.is_none();
    (0..).map(LawId).take(prog.laws.len().min(lir.laws.len())).filter(own).collect()
}

/// Rules on these laws. `claims` is what is known of declarations already; what a law needs beside it is looked at here.
pub fn prove(prog: &Program, lir: &Lir, laws: &[LawId], claims: &[Report], options: Options) -> Vec<LawReport> {
    let from = Instant::now();
    let mut ways: Vec<(LawId, Result<Way, String>)> = Vec::new();
    for &l in laws {
        let way = needs(lir, l).map(|needs| Way { under: needs.together.clone(), needs });
        ways.push((l, way));
    }
    let mut known = Known::default();
    loop {
        let mut asked: BTreeMap<Stage, BTreeSet<Asked>> = BTreeMap::new();
        for way in ways.iter_mut().filter_map(|(_, w)| w.as_mut().ok()) {
            loop {
                let mut open = BTreeSet::new();
                let mut waits = false;
                for l in way.laws() {
                    for stage in way.places(l) {
                        let under = way.under(&known, stage, l);
                        match known.of(stage, l, &under) {
                            None => {
                                waits = true;
                                asked.entry(stage).or_default().insert(Asked { law: l, under });
                            }
                            Some(a) if a.proof.is_err() => {
                                // With so many laws the search ran out. Before what leans on this one is dropped with
                                // it, it is asked with none but itself.
                                let alone: BTreeSet<LawId> = under.iter().copied().filter(|k| *k == l).collect();
                                if a.ran_out && known.of(stage, l, &alone).is_none() {
                                    waits = true;
                                    asked.entry(stage).or_default().insert(Asked { law: l, under: alone });
                                } else {
                                    open.insert(l);
                                }
                            }
                            Some(_) => {}
                        }
                    }
                }
                // Without itself there is nothing left to show.
                open.remove(&way.needs.law);
                if waits || open.is_empty() {
                    break;
                }
                way.under.retain(|l| !open.contains(l));
            }
        }
        if asked.is_empty() {
            break;
        }
        let stages: Vec<(Stage, Vec<Asked>)> =
            asked.into_iter().map(|(stage, asked)| (stage, asked.into_iter().collect())).collect();
        let n = u32::try_from(stages.len()).unwrap_or(u32::MAX);
        let one = |(): &mut (), i: u32| {
            let (stage, asked) = &stages[i as usize];
            let mentions: Vec<Mentions> = match stage {
                Stage::Step(r) if r.index() < prog.rules.len() => vec![mentions(prog, DeclRef::Rule(*r))],
                _ => Vec::new(),
            };
            let looks = stage::Look { lir, stage: *stage, mentions: mentions.first(), options };
            RunResult::<(), Known> { tally: looks.at(asked), failure: None, record: None }
        };
        known.add(decide(n, options.jobs.max(1), |()| Weight::Failed, || (), one).tally);
    }
    let name = |l: LawId| lir.law(l).info.qualified.clone();
    let facts = Facts::of(lir);
    let mut ends = Ends::new(prog, lir, &facts, claims, options);
    ways.into_iter()
        .map(|(l, way)| {
            let info = &lir.law(l).info;
            let mut report = LawReport {
                law: l,
                name: name(l),
                span: info.span,
                standing: Standing::Unknown { why: String::new(), open: Vec::new() },
                rules: Vec::new(),
                held: 0,
                wrong: Vec::new(),
                refused: Vec::new(),
                unsound: false,
                took: from.elapsed(),
            };
            match way {
                Ok(way) => {
                    conclude(lir, &way, &known, &mut report);
                    let rules = way.needs.rules.union(&way.needs.traced).copied().collect();
                    if let Standing::Proven { .. } = report.standing
                        && let Some(why) = ends.not_shown(&rules)
                    {
                        let why = format!("shown of every call that ends, and one may not: {why}");
                        report.standing = Standing::Unknown { why, open: Vec::new() };
                    }
                }
                Err(why) => report.standing = Standing::Unknown { why, open: Vec::new() },
            }
            if let Standing::Unknown { why, open } = &report.standing {
                match search(lir, &facts, l, options) {
                    Some(Searched::Held(bound)) => {
                        // The calls it traces were run. Those that only build a start were not.
                        let law = lir.law(l);
                        let others = law.start_rules.iter().filter(|r| !law.traced.contains(r)).copied().collect();
                        report.standing = match ends.not_shown(&others) {
                            None => Standing::Bounded { bound, why: why.clone(), open: open.clone() },
                            Some(why) => Standing::Unknown {
                                why: format!(
                                    "{bound} is what was run, and a call that builds a start may not end: {why}"
                                ),
                                open: open.clone(),
                            },
                        };
                    }
                    Some(Searched::Broken(b)) => report.standing = Standing::Refuted(b),
                    None => {}
                }
            }
            report
        })
        .collect()
}

/// What the answers and the runs say of one law together.
fn conclude(lir: &Lir, way: &Way, known: &Known, report: &mut LawReport) {
    let l = way.needs.law;
    let law: &Law = lir.law(l);
    let name = |l: &LawId| lir.law(*l).info.qualified.clone();
    let steps_of: BTreeSet<RuleId> = way.needs.rules.iter().chain(&way.needs.traced).copied().collect();
    report.rules = steps_of.iter().map(|r| lir.rule(*r).info.qualified.clone()).collect();
    let (mut steps, mut leans, mut open) = (0, BTreeSet::new(), Vec::new());
    let mut broken: Option<&Break> = None;
    // Its own proofs, those of the laws they lean on, and so on.
    let (mut counted, mut work) = (BTreeSet::from([l]), vec![l]);
    while let Some(l) = work.pop() {
        for stage in way.places(l) {
            let looked = known.looked.get(&stage);
            report.wrong.extend(looked.iter().flat_map(|k| &k.wrong).cloned());
            if l == way.needs.law
                && let Some(seen) = looked.and_then(|k| k.laws.get(&l))
            {
                // That it holds at the start says nothing of a step.
                if matches!(stage, Stage::Step(_)) || steps_of.is_empty() {
                    report.held += seen.held;
                }
                // One from a world that calls lead to says more.
                if let Some(b) = &seen.broken
                    && broken.is_none_or(|old| b.reached && !old.reached)
                {
                    broken = Some(b);
                }
            }
            let Some(answer) = known.of(stage, l, &way.under(known, stage, l)) else { continue };
            match &answer.proof {
                Ok(proof) => {
                    steps += proof.steps;
                    leans.extend(proof.leans.iter().copied());
                    work.extend(proof.leans.iter().filter(|k| counted.insert(**k)));
                }
                Err(why) if l == way.needs.law => open.push(Open {
                    at: match stage {
                        Stage::Start => Where::Start,
                        Stage::World | Stage::Answers => Where::World,
                        Stage::Step(r) => Where::Step(lir.rule(r).info.qualified.clone()),
                        Stage::Values => Where::Values,
                    },
                    ways: answer.open_ways.clone(),
                    why: if stage == Stage::Answers { format!("it may fail there: {why}") } else { why.clone() },
                    without: known.wanted(stage, l, &way.under(known, stage, l)).iter().map(name).collect(),
                }),
                Err(_) => {}
            }
            report.refused.extend(answer.refused.iter().map(|f| format!("{}: {f}", report.name)));
        }
    }
    report.wrong.sort();
    report.wrong.dedup();
    leans.remove(&l);
    report.standing = if let Some(b) = broken {
        report.unsound = open.is_empty();
        Standing::Refuted(b.clone())
    } else if !open.is_empty() {
        Standing::Unknown { why: "it does not follow that every step keeps it".into(), open }
    } else if !report.wrong.is_empty() {
        Standing::Unknown { why: "its terms are not what the program does".into(), open }
    } else if report.held == 0 {
        Standing::Unknown { why: "proved, but no run was found to try it on".into(), open }
    } else {
        Standing::Proven { by: way.needs.by, steps, leans: leans.iter().map(name).collect() }
    };
    if law.trace.is_none()
        && let Standing::Unknown { why, open } = &mut report.standing
        && let Some(o) = open.pop()
    {
        *why = o.why;
    }
}
