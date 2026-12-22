//! What the checks notice: the program with one thing in it another, many times over, and whether something turns red.

use super::choice::all;
use super::trial::{Trial, is_red};
use crate::{Loaded, Project, Reply};
use spec_lang_cache::Store;
use spec_lang_ir::DeclRef;
use spec_lang_mutate::{Mutant, changes, denials};
use spec_lang_testing::{Check, Config, Status};
use spec_lang_types::Checked;
use spec_lang_wire::{Json, Object};
use spec_lang_world::parallel::{RunResult, Tally, decide};
use spec_lang_world::{Digest, Weight};
use std::collections::BTreeMap;

/// What became of the mutants of some declarations.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mutants {
    /// Changes of a `fn` or a `rule`.
    pub changes: Fates,
    /// Tests, laws and claims that ask for the opposite.
    pub denials: Fates,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fates {
    /// No program came out: the toolchain noticed.
    pub refused: usize,
    /// How many each check was the first to notice.
    pub noticed: BTreeMap<String, usize>,
    /// In the order of the program.
    pub unnoticed: Vec<Unnoticed>,
}

/// A mutant under which every check passes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unnoticed {
    pub decl: String,
    /// `todo/board.slg:47:10`.
    pub at: String,
    pub op: &'static str,
    pub was: String,
    pub is: String,
    /// Checks that pass, though they saw another reply, argument or world than without the change: in each, one
    /// more thing asked for would notice it.
    pub seen_by: Vec<String>,
}

impl Fates {
    pub fn tried(&self) -> usize {
        self.refused + self.noticed.values().sum::<usize>() + self.unnoticed.len()
    }
}

enum Fate {
    Refused,
    Noticed(String),
    Unnoticed { seen_by: Vec<String> },
}

/// The fates by the number of the mutant.
#[derive(Default)]
struct ByNumber(Vec<Fate>);

impl Tally for ByNumber {
    fn add(&mut self, later: Self) {
        self.0.extend(later.0);
    }
}

/// Try the mutants of `decls` on a program whose checks are green. Each is judged by the checks that could read the
/// change, the quick kinds first, up to the first that turns red.
pub fn mutants(
    project: &Project,
    loaded: &Loaded<Checked>,
    decls: &[DeclRef],
    config: Config,
    store: &Store,
) -> Mutants {
    let p = &loaded.program.prog;
    let trial = Trial::of(project, loaded, config, store);
    let mut runs = trial.runs(loaded, true);
    let passed = all(loaded).into_iter().map(|c| runs.check(c)).filter(|c| c.status == Status::Pass);
    let judge = Judge { saw: passed.map(|c| (c.name, c.digest)).collect(), trial: &trial };
    let of = |make: fn(&_, _) -> Vec<Mutant>| decls.iter().flat_map(|d| make(p, *d)).collect::<Vec<Mutant>>();
    Mutants { changes: judge.fates(&of(changes), config.jobs), denials: judge.fates(&of(denials), config.jobs) }
}

struct Judge<'a> {
    trial: &'a Trial<'a>,
    /// What each check sees that passes without a change.
    saw: BTreeMap<String, Option<Digest>>,
}

impl Judge<'_> {
    fn fates(&self, mutants: &[Mutant], jobs: usize) -> Fates {
        let count = u32::try_from(mutants.len()).unwrap_or(u32::MAX);
        let judge = |(): &mut (), i: u32| {
            let fate = mutants.get(i as usize).map(|m| self.fate(m));
            RunResult::<(), ByNumber> { tally: ByNumber(fate.into_iter().collect()), failure: None, record: None }
        };
        let judged = decide(count, jobs, |()| Weight::Failed, || (), judge).tally.0;
        let mut fates = Fates::default();
        for (m, fate) in mutants.iter().zip(judged) {
            match fate {
                Fate::Refused => fates.refused += 1,
                Fate::Noticed(check) => *fates.noticed.entry(check).or_default() += 1,
                Fate::Unnoticed { seen_by } => fates.unnoticed.push(self.unnoticed(m, seen_by)),
            }
        }
        fates
    }

    fn unnoticed(&self, m: &Mutant, seen_by: Vec<String>) -> Unnoticed {
        let p = &self.trial.base.program.prog;
        Unnoticed {
            decl: p.qualified(p.info(m.decl)),
            at: p.location(m.span).to_string(),
            op: m.op.as_str(),
            was: m.was(p).to_string(),
            is: m.text.clone(),
            seen_by,
        }
    }

    fn fate(&self, m: &Mutant) -> Fate {
        let Some(changed) = self.trial.load(m) else { return Fate::Refused };
        let p = &changed.program.prog;
        // A test or a law that asks for the opposite is asked itself.
        let itself = matches!(m.decl, DeclRef::Test(_) | DeclRef::Law(_)).then_some(m.decl);
        let is_asked = |c: &Check| itself.is_none_or(|d| c.decl() == d) && self.saw.contains_key(&c.name(p));
        let checks: Vec<Check> = self.trial.touched(&changed).into_iter().filter(is_asked).collect();
        let mut runs = self.trial.runs(&changed, false);
        if let Some(red) = checks.iter().map(|c| runs.check(*c)).find(is_red) {
            return Fate::Noticed(red.name);
        }
        let mut runs = self.trial.runs(&changed, true);
        let other = |c: &Check| self.saw.get(&c.name(p)) != Some(&runs.check(*c).digest);
        Fate::Unnoticed { seen_by: checks.iter().copied().filter(other).map(|c| c.name(p)).collect() }
    }
}

impl Mutants {
    /// The reply of the run without a change, and these.
    pub fn tell(&self, reply: Reply) -> Reply {
        reply.with("mutants", self.json())
    }

    fn json(&self) -> Object {
        Object::new().set("changes", self.changes.json()).set("denials", self.denials.json())
    }
}

impl Fates {
    fn json(&self) -> Object {
        let unnoticed = |u: &Unnoticed| {
            Object::new()
                .set("decl", &u.decl)
                .set("at", &u.at)
                .set("op", u.op)
                .set("was", &u.was)
                .set("is", &u.is)
                .set("seenBy", &u.seen_by)
        };
        Object::new()
            .set("tried", self.tried())
            .set("refused", self.refused)
            .set("noticed", self.noticed.iter().map(|(check, n)| (check.as_str(), *n)).collect::<Object>())
            .set("unnoticed", self.unnoticed.iter().map(unnoticed).collect::<Json>())
    }
}
