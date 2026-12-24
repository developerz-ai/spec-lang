//! What was always true of a program and stands nowhere: the requirement that nobody wrote down, as a question with its
//! law ready to be added.
//!
//! | Module | Holds |
//! |---|---|
//! | `places` | where a program keeps what, read off its types |
//! | `forms` | the guesses about states: what never changes, what is never left, what agrees |
//! | `functions` | the guesses about functions: what an answer has to do with what was given |
//! | `scratch` | guesses as laws in the text of the program |
//! | `sieve` | those that are never false on many traces and draws |
//! | `weigh` | the small mistakes that each of them would catch |
//! | `trial` | one guess alone in the program, tried much harder, and a mistake that it catches |
//! | `tell` | the offers as text and JSON |
//!
//! No model is in it. A law that is offered held on every run that was tried, and may be false all the same: the offer
//! says how many runs that were.

mod forms;
mod functions;
mod places;
mod scratch;
mod sieve;
mod tell;
mod trial;
mod weigh;

use crate::edit::{Change, Edit, Request};
use crate::pin::only;
use crate::test::{all, is_red};
use crate::{Loaded, Project};
use forms::Guess;
use places::Names;
use sieve::Held;
use spec_lang_cache::{Store, run};
use spec_lang_engine::Value;
use spec_lang_engine::watch::Largest;
use spec_lang_ir::*;
use spec_lang_testing::{Allowance, Config, Sampler};
use spec_lang_types::Checked;
use spec_lang_world::stack::with_stack;
use std::collections::BTreeSet;
use trial::{Bench, Tried};
use weigh::{Noticing, Scales, Weighed};

/// More than so many at a time is a list nobody reads to its end.
const TOGETHER: usize = 5;

/// Of so many of the mistakes that a guess catches it is asked whether a check of the program notices them.
const ASKED: usize = 6;

/// What nobody has written down yet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Offered {
    /// Those that would catch most come first.
    pub offers: Vec<Offer>,
    /// How many guesses were asked, and how many of them were never false.
    pub guesses: usize,
    pub held: usize,
    /// Of those: how many the types or the laws of the program say already.
    pub said: usize,
    /// How many no small mistake would break: they teach nothing.
    pub idle: usize,
    /// How many catch nothing that those above do not catch.
    pub beside: usize,
    /// How many were false when they were tried harder.
    pub broke: usize,
    /// Those that held, though nobody has been where they could break.
    pub unseen: Vec<Unseen>,
    /// How many small mistakes were tried, and how many wait.
    pub tried: usize,
    pub waiting: usize,
}

/// A law that nobody has written, and what speaks for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub name: String,
    pub module: String,
    /// In plain words.
    pub says: String,
    /// The law as source.
    pub law: String,
    pub hard: Hard,
    /// How many of the small mistakes it catches, and how many of those no check of the program noticed.
    pub catches: usize,
    pub alone: usize,
    pub mistake: Mistake,
    /// The answers, each a request to `edit`: the law, and a test of a case in which it does not hold.
    pub yes: Request,
    pub no: Option<Request>,
}

impl Offer {
    /// `ledger.balance_is_conserved`.
    pub fn path(&self) -> String {
        format!("{}.{}", self.module, self.name)
    }

    /// The edit that adds it, with the text `why` as its `@why`.
    pub fn with_reason(&self, why: Option<&str>) -> Request {
        why.map_or_else(|| self.yes.clone(), |why| adds(&self.module, format!("@why({why})\n{}", self.law)))
    }
}

/// The request that puts a declaration into a module.
fn adds(module: &str, with: String) -> Request {
    only(Edit { target: module.to_string(), base: None, change: Change::Add { place: None, with } })
}

/// How hard somebody tried to break it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hard {
    /// Traces, or draws of a law over values.
    pub runs: u32,
    /// The steps of the longest trace; 0 of a law over values.
    pub steps: u32,
    /// How many traces began in a drawn world that the laws allow.
    pub lawful: u32,
    /// The longest text and the longest list, set or map that it was asked of. Of longer ones nothing is known.
    pub largest: Largest,
}

/// A small mistake that the law would catch, and the run that shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mistake {
    pub at: String,
    pub was: String,
    pub is: String,
    /// The start and the calls of the run, or the values, a line each.
    pub run: Vec<String>,
    /// The check of the program that notices it too, if one does.
    pub noticed_by: Option<String>,
}

/// A place that no run came to, or that stopped one, which keeps a law from being offered.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Unseen {
    pub at: String,
    /// What is written there, and how it went: `was never taken`, `was hardly ever true`, `stopped a run with E-CLAIM`.
    pub what: String,
    pub how: String,
    /// What is not offered for it.
    pub says: Vec<String>,
}

/// Hears of each offer once it stands, with its number.
pub type Heard<'a> = &'a (dyn Fn(usize, &Offer) + Sync);

/// Look at `decls`, the states, functions and rules somebody means; `heard` is told of each offer when it is found. A
/// program with a red check has another question to answer first.
pub fn laws(
    project: &Project,
    loaded: &Loaded<Checked>,
    decls: &[DeclRef],
    config: Config,
    store: &Store,
    heard: Heard<'_>,
) -> Result<Offered, String> {
    with_stack(|| look(project, loaded, decls, config, store, heard))
}

fn look(
    project: &Project,
    loaded: &Loaded<Checked>,
    decls: &[DeclRef],
    config: Config,
    store: &Store,
    heard: Heard<'_>,
) -> Result<Offered, String> {
    let checks = run(&loaded.program, loaded.index(), &all(loaded), config, store);
    if let Some(red) = checks.report.checks.iter().find(|c| is_red(c)) {
        return Err(format!("{} is red: what the program should do there is said, and it does not", red.name));
    }
    let trials = store.trials();
    let guesses = guesses(loaded, decls, config);
    let mut out = Offered { guesses: guesses.len(), ..Offered::default() };
    if guesses.is_empty() {
        return Ok(out);
    }
    let first = scratch::written(project, loaded, &guesses, &trials)?;
    out.guesses = first.laws.iter().flatten().count();
    let sieved = sieve::sieve(&first, &guesses, config);
    (out.said, out.held) = (sieved.said, sieved.held.len() + sieved.said);
    let held = with_joined(&first.loaded.program.prog, sieved.held);
    if held.is_empty() {
        return Ok(out);
    }
    let written: Vec<Guess> = held.iter().map(|h| h.guess.clone()).collect();
    let second = scratch::written(project, loaded, &written, &trials)?;
    let weighed =
        Scales { project, scratch: &second, held: &held, of_a_trace: sieved.of_a_trace, config, store: &trials }
            .weigh();
    (out.tried, out.waiting) = (weighed.tried, weighed.waiting);
    let noticing = Noticing::of(project, loaded, config, store);
    let bench = Bench { project, base: loaded, config, store: &trials, heard };
    choose(&bench, &held, &weighed, &noticing, &mut out);
    Ok(out)
}

/// Every guess about what `decls` are.
fn guesses(loaded: &Loaded<Checked>, decls: &[DeclRef], config: Config) -> Vec<Guess> {
    let p = &loaded.program.prog;
    let homes: BTreeSet<ModuleId> = decls.iter().map(|d| p.info(*d).module).collect();
    let mut out = Vec::new();
    for home in homes {
        let names = Names { p, home };
        let is_meant = |g: &Guess| match &g.asks {
            forms::Asks::Steps { states, .. } | forms::Asks::States { states } => {
                states.iter().any(|s| decls.contains(&DeclRef::State(*s)))
            }
            forms::Asks::Values { .. } => true,
        };
        out.extend(forms::of_states(names, &constants(loaded, home, config)).into_iter().filter(is_meant));
        let among = |f| decls.contains(&DeclRef::Fn(f));
        out.extend(functions::of_functions(names, loaded.index(), &among));
    }
    // Two forms may come to one claim.
    let mut seen = BTreeSet::new();
    out.retain(|g| seen.insert((g.home, g.claim.clone())));
    out
}

/// The whole numbers that a module has a name of its own for.
fn constants(loaded: &Loaded<Checked>, home: ModuleId, config: Config) -> Vec<(String, i128)> {
    let p = &loaded.program.prog;
    let Ok(mut it) = Sampler::new(&loaded.program, config, Allowance::default()).interp() else { return Vec::new() };
    let value = |d| {
        let DeclRef::Const(c) = d else { return None };
        match it.eval_closed(&p.constant(c).value) {
            Ok(Value::Int(n)) => Some((p.name_in(home, d).filter(|name| !name.contains('.'))?, n)),
            _ => None,
        }
    };
    p.own().filter_map(value).collect()
}

/// `held`, and what several of them say together.
fn with_joined(p: &Program, held: Vec<Held>) -> Vec<Held> {
    let pairs: Vec<(&Guess, &BTreeSet<RuleId>)> = held.iter().map(|h| (&h.guess, &h.rules)).collect();
    let whole = |rules: &BTreeSet<RuleId>, g: &Guess| {
        held.iter().any(|h| h.is_whole && h.rules == *rules && h.guess.asks == g.asks)
    };
    let joined: Vec<Held> = forms::joined(p, &pairs)
        .into_iter()
        .map(|(guess, rules)| Held { is_whole: whole(&rules, &guess), guess, rules })
        .collect();
    held.into_iter().chain(joined).collect()
}

/// The offers one after the other: always the guess that catches most of what those before it do not, tried alone; then
/// those that catch the same and speak of something else.
fn choose(bench: &Bench<'_>, held: &[Held], weighed: &Weighed, noticing: &Noticing<'_>, out: &mut Offered) {
    let mut left: Vec<usize> = Vec::new();
    for (h, caught) in weighed.caught.iter().enumerate() {
        if caught.is_empty() {
            out.idle += 1;
        } else if caught.is_subset(&weighed.by_laws) {
            // Whatever breaks it breaks a law that the program has.
            out.said += 1;
        } else {
            left.push(h);
        }
    }
    // Asking all checks of a program is dear, so only those that would show a guess best are asked about.
    let which: BTreeSet<usize> = left.iter().flat_map(|h| weighed.caught[*h].iter().take(ASKED)).copied().collect();
    noticing.look(&weighed.mistakes, &which);
    let alone = |h: usize| weighed.caught[h].iter().filter(|m| noticing.is_new(**m)).copied().collect::<BTreeSet<_>>();
    let (mut covered, mut names, mut spoken) = (BTreeSet::<usize>::new(), BTreeSet::new(), Vec::new());
    while out.offers.len() < TOGETHER {
        let worth = |h: &usize| {
            let new = |of: &BTreeSet<usize>| of.difference(&covered).count();
            let g = &held[*h].guess;
            let is_other = !spoken.iter().any(|of: &BTreeSet<DeclRef>| of.is_superset(&g.asks.of()));
            (new(&alone(*h)), new(&weighed.caught[*h]), is_other, std::cmp::Reverse((g.rank, g.claim.len())))
        };
        let Some(best) = left.iter().copied().max_by_key(worth) else { break };
        if let (_, 0, false, _) = worth(&best) {
            break;
        }
        left.retain(|h| *h != best);
        let (caught, new) = (&weighed.caught[best], alone(best));
        // A mistake that nobody else notices shows best what the law is for.
        let shows: Vec<usize> = new.iter().chain(caught.difference(&new)).copied().take(trial::SHOWS).collect();
        noticing.look(&weighed.mistakes, &shows.iter().copied().collect());
        let shows: Vec<_> = shows.into_iter().map(|m| (&weighed.mistakes[m], noticing.by(m))).collect();
        match bench.try_out(&held[best], &shows, &mut names) {
            Tried::Stands(offer) => {
                covered.extend(caught);
                spoken.push(held[best].guess.asks.of());
                let offer = Offer { catches: caught.len(), alone: new.len(), ..*offer };
                (bench.heard)(out.offers.len() + 1, &offer);
                out.offers.push(offer);
            }
            Tried::Broke => out.broke += 1,
            Tried::Unseen(place) => {
                match out.unseen.iter_mut().find(|u| (&u.at, &u.what, &u.how) == (&place.at, &place.what, &place.how)) {
                    Some(there) => there.says.extend(place.says),
                    None => out.unseen.push(place),
                }
            }
            Tried::Idle => out.idle += 1,
        }
    }
    out.beside = left.len();
}
