//! Which guesses are never false as far as traces and draws show, and of which rules.

use super::forms::{Asks, Guess, Piece};
use super::scratch::Scratch;
use spec_lang_ir::visit::reaches_foreign;
use spec_lang_ir::*;
use spec_lang_testing::{Allowance, Asks as Asked, Check, Config, Runner, Status, Survey};
use spec_lang_types::Checked;
use spec_lang_world::Weight;
use spec_lang_world::parallel::{RunResult, Tally, decide};
use std::collections::{BTreeMap, BTreeSet};

/// The evaluation steps that one run may take.
pub(super) const EACH: u64 = 1_000_000;

/// After so many evaluation steps the guesses of a module are not asked of more traces.
const ENOUGH: u64 = 60_000_000;

/// What a guess about values may take, one that comes to the end of it is no guess any more.
const FOR_ONE: u64 = 2_000_000;

/// So many drawn worlds say whether a law of single states is news.
const WORLDS: u32 = 1_000;

/// A guess that was never false.
#[derive(Clone, Debug)]
pub(super) struct Held {
    pub(super) guess: Guess,
    /// The rules that it holds for; none of a law over values.
    pub(super) rules: BTreeSet<RuleId>,
    /// Those are all that write what it reads.
    pub(super) is_whole: bool,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Sieved {
    pub(super) held: Vec<Held>,
    /// How many hold in every world that types and laws allow.
    pub(super) said: usize,
    /// The evaluation steps of a trace, where they are most.
    pub(super) of_a_trace: u64,
}

/// What a step of each rule can cause: a break by any of those is a break of the rule.
pub(super) type Causes = BTreeMap<RuleId, BTreeSet<RuleId>>;

pub(super) fn causes(p: &Program, rules: &BTreeSet<RuleId>) -> Causes {
    let of = |r: RuleId| p.caused_by(&TraceSet { rules: vec![r], writers: Vec::new() }).into_iter().collect();
    rules.iter().map(|r| (*r, of(*r))).collect()
}

/// What `laws` say when each is asked of the steps of these rules and of what they cause.
pub(super) fn asks(causes: &Causes, laws: &[(LawId, &BTreeSet<RuleId>)]) -> Vec<Asked> {
    let of = |rules: &BTreeSet<RuleId>| rules.iter().filter_map(|r| causes.get(r)).flatten().copied().collect();
    laws.iter().map(|(law, rules)| Asked { law: *law, of: of(rules) }).collect()
}

/// A guess that is still in it.
struct Alive {
    at: usize,
    law: LawId,
    rules: BTreeSet<RuleId>,
    moved: BTreeSet<RuleId>,
}

pub(super) fn sieve(scratch: &Scratch, guesses: &[Guess], config: Config) -> Sieved {
    let mut out = Sieved::default();
    let homes: BTreeSet<ModuleId> = guesses.iter().map(|g| g.home).collect();
    for home in homes {
        over_traces(scratch, guesses, home, config, &mut out);
    }
    over_values(scratch, guesses, config, &mut out);
    out
}

/// The guesses of one module that speak of traces, all on the same ones: a few first, for most are false at once.
fn over_traces(scratch: &Scratch, guesses: &[Guess], home: ModuleId, config: Config, out: &mut Sieved) {
    let p = &scratch.loaded.program.prog;
    let mut alive: Vec<Alive> = Vec::new();
    let mut all: BTreeMap<usize, BTreeSet<RuleId>> = BTreeMap::new();
    for (at, (g, law)) in guesses.iter().zip(&scratch.laws).enumerate() {
        let Some(law) = law.filter(|_| g.home == home && !matches!(g.asks, Asks::Values { .. })) else { continue };
        let Some((_, traced)) = p.law(law).trace() else { continue };
        let of: BTreeSet<RuleId> = traced.rules.iter().copied().collect();
        let rules = of.iter().copied().filter(|r| !reaches_foreign(p, *r)).collect();
        all.insert(at, of);
        alive.push(Alive { at, law, rules, moved: BTreeSet::new() });
    }
    let calls: BTreeSet<RuleId> = alive.iter().flat_map(|a| a.rules.iter().copied()).collect();
    if calls.is_empty() {
        return;
    }
    let ids: BTreeSet<LawId> = scratch.laws.iter().flatten().copied().collect();
    let survey = Survey::of(&scratch.loaded.program, &calls, &ids, config, EACH);
    let causes = causes(p, &calls);
    let by = |set: &BTreeSet<RuleId>, r: &RuleId| causes.get(r).is_some_and(|of| !of.is_disjoint(set));
    let (mut accepted, mut from, mut spent) = (BTreeSet::new(), 0u32, 0u64);
    for to in [config.traces / 10, config.traces / 2, config.traces * 2] {
        // As many more as the steps are there for: those that come cost what those before did.
        let of_one = (spent / u64::from(from.max(1))).max(1);
        let left = u32::try_from(ENOUGH.saturating_sub(spent) / of_one).unwrap_or(u32::MAX);
        let to = if from == 0 { to } else { to.min(from.saturating_add(left)) };
        if from == to {
            break;
        }
        let laws: Vec<(LawId, &BTreeSet<RuleId>)> = alive.iter().map(|a| (a.law, &a.rules)).collect();
        let seen = survey.look(from..to, &asks(&causes, &laws));
        (from, spent) = (to, spent + seen.steps);
        accepted.extend(seen.accepted);
        for (a, said) in alive.iter_mut().zip(&seen.laws) {
            let is_of_steps = matches!(guesses[a.at].asks, Asks::Steps { .. });
            if said.broken_alone || !is_of_steps && said.is_broken() {
                a.rules.clear();
            }
            a.rules.retain(|r| !by(&said.broken_by, r));
            a.moved.extend(a.rules.iter().filter(|r| by(&said.moved_by, r)).copied().collect::<Vec<_>>());
        }
        alive.retain(|a| !a.rules.is_empty());
    }
    // A rule that does not write a number leaves it as it is.
    let leaves = |at: usize, holds: &BTreeSet<RuleId>| -> BTreeSet<RuleId> {
        calls.iter().filter(|r| holds.contains(r) || !all[&at].contains(r)).copied().collect()
    };
    out.of_a_trace = out.of_a_trace.max(spent / u64::from(from.max(1)));
    let sums: Vec<(Vec<String>, BTreeSet<RuleId>)> = alive
        .iter()
        .filter_map(|a| match &guesses[a.at].piece {
            Some(Piece::Sum(of)) => Some((parts(of), leaves(a.at, &a.rules))),
            _ => None,
        })
        .collect();
    let is_of_states = |a: &Alive| matches!(guesses[a.at].asks, Asks::States { .. });
    let of_states: Vec<LawId> = alive.iter().filter(|a| is_of_states(a)).map(|a| a.law).collect();
    let news = survey.news(&of_states, WORLDS);
    let news: BTreeSet<LawId> = of_states.into_iter().zip(news).filter(|(_, is)| *is).map(|(l, _)| l).collect();
    for a in alive {
        let g = &guesses[a.at];
        let moved: BTreeSet<RuleId> = a.moved.intersection(&a.rules).copied().collect();
        let is_whole = a.rules == all[&a.at];
        match (&g.asks, &g.piece) {
            (Asks::States { .. }, piece) if *piece != Some(Piece::Count) && !news.contains(&a.law) => out.said += 1,
            // A rule that lets nobody in changes nothing either.
            (_, Some(Piece::Idle)) if a.rules.is_subset(&accepted) => {
                out.held.push(Held { guess: g.clone(), rules: a.rules, is_whole: false });
            }
            (_, Some(Piece::Idle)) => {}
            _ if moved.is_empty() => {}
            (_, Some(Piece::Sum(of))) if of.len() > 1 && !together(&parts(of), &moved, &sums) => {}
            _ => out.held.push(Held { guess: g.clone(), rules: if is_whole { a.rules } else { moved }, is_whole }),
        }
    }
}

fn parts(of: &[super::places::Measure]) -> Vec<String> {
    of.iter().map(|m| format!("{:?}{}", m.state, m.how)).collect()
}

/// Whether these numbers need each other: no part of them comes to the same by itself under all of these rules. What is
/// in stock and what is in a cart do under one rule, a cart and what is sold under another: the three belong together.
fn together(of: &[String], rules: &BTreeSet<RuleId>, sums: &[(Vec<String>, BTreeSet<RuleId>)]) -> bool {
    let is_part = |x: &Vec<String>| x.len() < of.len() && x.iter().all(|m| of.contains(m));
    !sums.iter().any(|(x, holds)| is_part(x) && holds.is_superset(rules))
}

/// What so many draws say of a law over values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Verdict {
    Holds,
    False,
    /// It asked nothing, had not enough steps, or something else stopped it.
    Unknown,
}

#[derive(Default)]
struct Verdicts(Vec<(Verdict, u64)>);

impl Tally for Verdicts {
    fn add(&mut self, later: Self) {
        self.0.extend(later.0);
    }
}

/// What so many runs say of each of `laws` in `program`, each with steps of its own, and the steps of all.
pub(super) fn hold(program: &Checked, laws: &[LawId], config: Config) -> (Vec<Verdict>, u64) {
    let config_of_one = Config { jobs: 1, digests: false, verdict_only: true, ..config };
    let one = |(): &mut (), i: u32| {
        let judged = laws.get(i as usize).map(|l| {
            let steps = Allowance { each: EACH, together: FOR_ONE };
            let check = Runner::allowed(program, config_of_one, steps).check(Check::Law(*l)).check;
            let verdict = match &check.diag {
                None if check.status == Status::Pass && !check.vacuous => Verdict::Holds,
                Some(d) if d.code == "F-LAW" => Verdict::False,
                _ => Verdict::Unknown,
            };
            (verdict, check.took.steps)
        });
        RunResult::<(), Verdicts> { tally: Verdicts(judged.into_iter().collect()), failure: None, record: None }
    };
    let many = u32::try_from(laws.len()).unwrap_or(u32::MAX);
    let all = decide(many, config.jobs, |()| Weight::Failed, || (), one).tally.0;
    (all.iter().map(|(verdict, _)| *verdict).collect(), all.iter().map(|(_, took)| took).sum())
}

fn over_values(scratch: &Scratch, guesses: &[Guess], config: Config, out: &mut Sieved) {
    let mut alive: Vec<(usize, LawId)> = guesses
        .iter()
        .zip(&scratch.laws)
        .enumerate()
        .filter_map(|(at, (g, law))| Some((at, law.filter(|_| matches!(g.asks, Asks::Values { .. }))?)))
        .collect();
    for runs in [config.runs / 10, config.runs, config.runs * 4] {
        let laws: Vec<LawId> = alive.iter().map(|(_, l)| *l).collect();
        let (holds, _) = hold(&scratch.loaded.program, &laws, Config { runs: runs.max(1), ..config });
        let mut holds = holds.into_iter();
        alive.retain(|_| holds.next() == Some(Verdict::Holds));
    }
    let held = |(at, _): (usize, LawId)| Held { guess: guesses[at].clone(), rules: BTreeSet::new(), is_whole: true };
    out.held.extend(alive.into_iter().map(held));
}
