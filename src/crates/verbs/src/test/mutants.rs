//! What the checks notice: the program with one thing in it another, many times over, and whether something turns red.

use super::choice::all;
use super::trial::{ALLOWED, Trial, is_red, like};
use crate::{Loaded, Project, Reply};
use spec_lang_cache::Store;
use spec_lang_ir::DeclRef;
use spec_lang_mutate::{Mutant, changes, denials};
use spec_lang_testing::{Allowance, Check, Config, Status};
use spec_lang_types::Checked;
use spec_lang_wire::{Json, Object};
use spec_lang_world::Digest;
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
    /// How many each check stopped on because it took more steps than it may: whether it would notice is not known.
    pub undecided: BTreeMap<String, usize>,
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
        self.refused + self.undecided.values().chain(self.noticed.values()).sum::<usize>() + self.unnoticed.len()
    }
}

/// What became of one mutant.
pub(crate) enum Fate<T> {
    Refused,
    /// The check that stopped on it.
    Undecided(String),
    /// The first check that noticed it.
    Noticed(String),
    /// What somebody made of the changed program.
    Unnoticed(T),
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
    let judge = Judge::of(&trial);
    let of = |make: fn(&_, _) -> Vec<Mutant>| decls.iter().flat_map(|d| make(p, *d)).collect::<Vec<Mutant>>();
    Mutants { changes: judge.fates(&of(changes), config.jobs), denials: judge.fates(&of(denials), config.jobs) }
}

/// Says of a mutant what the checks notice that pass without it.
pub(crate) struct Judge<'a> {
    trial: &'a Trial<'a>,
    allowed: Allowance,
    /// What each check sees that passes without a change.
    saw: BTreeMap<String, Option<Digest>>,
}

impl<'a> Judge<'a> {
    pub(crate) fn of(trial: &'a Trial<'a>) -> Self {
        let mut runs = trial.runs(trial.base, Config { digests: true, ..trial.config }, Allowance::default());
        let passed = all(trial.base).into_iter().map(|c| runs.check(c)).filter(|c| c.status == Status::Pass);
        let saw = passed.map(|c| (c.name, c.digest)).collect();
        // All of the checks with one change may take twice what they take without it, if that is more.
        let together = ALLOWED.together.max(runs.steps().saturating_mul(2));
        Judge { saw, allowed: like(runs.longest(), Allowance { together, ..ALLOWED }), trial }
    }

    fn fates(&self, mutants: &[Mutant], jobs: usize) -> Fates {
        let judged = Trial::each(mutants, jobs, |m| self.fate(m, |changed, checks| self.seen_by(changed, checks)));
        let mut fates = Fates::default();
        for (m, fate) in mutants.iter().zip(judged) {
            match fate {
                Fate::Refused => fates.refused += 1,
                Fate::Undecided(check) => *fates.undecided.entry(check).or_default() += 1,
                Fate::Noticed(check) => *fates.noticed.entry(check).or_default() += 1,
                Fate::Unnoticed(seen_by) => fates.unnoticed.push(self.unnoticed(m, seen_by)),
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

    /// `then` is told the program with a mutant that no check notices, and the checks that could have.
    pub(crate) fn fate<T>(&self, m: &Mutant, then: impl FnOnce(&Loaded<Checked>, &[Check]) -> T) -> Fate<T> {
        let Some(changed) = self.trial.load(m) else { return Fate::Refused };
        let p = &changed.program.prog;
        // A test or a law that asks for the opposite is asked itself.
        let itself = matches!(m.decl, DeclRef::Test(_) | DeclRef::Law(_)).then_some(m.decl);
        let is_asked = |c: &Check| itself.is_none_or(|d| c.decl() == d) && self.saw.contains_key(&c.name(p));
        let checks: Vec<Check> = self.trial.touched(&changed).into_iter().filter(is_asked).collect();
        let mut runs = self.trial.runs(&changed, self.trial.config, self.allowed);
        if let Some(red) = checks.iter().map(|c| runs.check(*c)).find(is_red) {
            return if runs.ran_out() { Fate::Undecided(red.name) } else { Fate::Noticed(red.name) };
        }
        Fate::Unnoticed(then(&changed, &checks))
    }

    /// Those of `checks` that see something else in the changed program.
    fn seen_by(&self, changed: &Loaded<Checked>, checks: &[Check]) -> Vec<String> {
        let p = &changed.program.prog;
        let mut runs = self.trial.runs(changed, Config { digests: true, ..self.trial.config }, Allowance::default());
        let other = |c: &Check| self.saw.get(&c.name(p)) != Some(&runs.check(*c).digest);
        checks.iter().copied().filter(other).map(|c| c.name(p)).collect()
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
        let by_check =
            |of: &BTreeMap<String, usize>| of.iter().map(|(check, n)| (check.as_str(), *n)).collect::<Object>();
        Object::new()
            .set("tried", self.tried())
            .set("refused", self.refused)
            .set("undecided", by_check(&self.undecided))
            .set("noticed", by_check(&self.noticed))
            .set("unnoticed", self.unnoticed.iter().map(unnoticed).collect::<Json>())
    }
}
