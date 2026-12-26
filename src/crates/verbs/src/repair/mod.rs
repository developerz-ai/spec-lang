//! What would make a red check green. Nothing is offered that was not run: a fix is an edit with which the program
//! loads, the check passes, and no check fails that passed before.
//!
//! The edits are the ones of [`spec_lang_mutate::repairs`]: one sign, number, name or order for another, in a `fn` or
//! `rule` the check reaches. What they do to the promises of the program nobody has asked, so each is `unknown`.

mod asked;
mod call;
mod examples;
mod library;
mod local;
mod member;
mod offered;
mod red;
mod search;
mod spent;
#[cfg(test)]
#[allow(clippy::panic, clippy::unwrap_used)]
mod tests;

pub(crate) use local::localised;

use crate::test::{ALLOWED, Trial, is_red};
use crate::{Loaded, Project};
use offered::{Tried, missing_law};
use red::Red;
use search::{Mended, Search, Searched};
use spec_lang_cache::Store;
use spec_lang_diag::Diag;
use spec_lang_diag::contract::Cost;
use spec_lang_testing::{Allowance, Check, CheckResult, Config, Status, Stops, checks};
use spec_lang_types::Checked;
use std::collections::{BTreeMap, BTreeSet};

/// Red checks that are given fixes: the first of a report, one a cause. They are looked at in one search.
const CHECKS: usize = 3;
/// They are tried so many at a time, whatever the threads: after each lot the search may end.
const LOT: usize = 8;
/// Evaluation steps after which no other lot is begun, with what it takes to load the programs ([`Trial::loading`]), for
/// all checks of a report together. Whoever asks whether the checks pass is not to wait for this longer than for them. It
/// is no part of what they took, for that hangs on the threads ([`CheckResult::took`]).
const WORK: u64 = 5_000_000;
/// What the check may take with one edit, and what all the others may.
const ONE: Allowance = Allowance { together: 5_000_000, ..ALLOWED };
const OTHERS: Allowance = Allowance { together: 20_000_000, ..ALLOWED };

/// Where a mend is looked for.
#[derive(Clone, Copy, Debug)]
pub enum Among<'a> {
    /// In all that a red check came to: up to three.
    All,
    /// In the declarations of these names, which somebody has just changed: the first that holds.
    Changed(&'a [String]),
}

/// Put into the diagnostic of each of the first red checks of `results` the edits that mend it. They are of the program
/// `loaded`, all of its checks or some: one that is not among them and turns red with an edit was green, for all that
/// is known. Where `stops` says that nobody wants them any more, no other edit is tried.
pub fn repair(
    project: &Project,
    loaded: &Loaded<Checked>,
    results: &mut [CheckResult],
    among: Among<'_>,
    config: Config,
    store: &Store,
    stops: Stops<'_>,
) {
    let p = &loaded.program.prog;
    let before = results.to_vec();
    let mut red: Vec<usize> = (0..before.len()).filter(|i| is_mendable(&before, *i)).collect();
    // What is said of the first with the same cause is said once.
    for i in (0..before.len()).filter(|i| !red.contains(i)) {
        results[i].diag.as_mut().and_then(Diag::take_guess);
    }
    if red.is_empty() {
        return;
    }
    let trial = Trial::of(project, loaded, config, store);
    let red_before: BTreeSet<&str> = before.iter().filter(|c| is_red(c)).map(|c| c.name.as_str()).collect();
    let all: BTreeMap<String, Check> = checks(p).into_iter().map(|c| (c.name(p), c)).collect();
    // What the first fix of an earlier check mends too, by that check.
    let mut mended: BTreeMap<String, String> = BTreeMap::new();
    let (mut open, mut left) = (CHECKS, WORK);
    for i in red.iter().take(CHECKS).copied().collect::<Vec<_>>() {
        let Some(d) = results[i].diag.as_mut().filter(|_| !mended.contains_key(&before[i].name) && !stops()) else {
            continue;
        };
        let Some(guess) = d.guess().cloned() else { continue };
        let Some((tried, spent)) = missing_law(&trial, &before[i].name, &guess, &red_before) else { continue };
        left = left.saturating_sub(spent.work(&trial));
        match tried {
            Tried::Mends(fix) => {
                d.take_guess();
                d.notes.push(guess.does);
                mends(d, vec![fix], &before[i].name, &mut mended);
                red.retain(|other| *other != i);
                open -= 1;
            }
            Tried::Not(why) => {
                d.take_guess();
                d.notes.push(why);
            }
            Tried::Open => {}
        }
    }
    drop_mended(&mut red, &before, results, &mended);
    while open > 0 && left > 0 && !red.is_empty() && !stops() {
        let batch = red.drain(..red.len().min(open));
        let places: Vec<usize> = batch.filter(|i| all.contains_key(&before[*i].name)).collect();
        let red_of = |i: &usize| Some(Red::of(&trial, *all.get(&before[*i].name)?, before[*i].case.as_ref()));
        let reds = Trial::each(&places, config.jobs, red_of).into_iter().flatten().collect();
        let search = Search::of(&trial, reds, &red_before);
        let Searched { fixes, cost, work } = search.run(among, left, config.jobs, stops);
        left = left.saturating_sub(work);
        for ((i, red), fixes) in places.into_iter().zip(&search.reds).zip(fixes) {
            let Some(d) = &mut results[i].diag else { continue };
            if let Some(first) = mended.get(&red.name) {
                also_mended(d, first);
                continue;
            }
            open -= 1;
            d.refused = red.tempting(d);
            mends(d, fixes, &red.name, &mut mended);
            d.cost = Some(cost).filter(|c| *c != Cost::default());
        }
        drop_mended(&mut red, &before, results, &mended);
    }
}

/// Give the red check `name` its `fixes`, and note which others the first of them mends.
fn mends(d: &mut Diag, fixes: Vec<Mended>, name: &str, mended: &mut BTreeMap<String, String>) {
    if let Some(first) = fixes.first() {
        d.related = first.mends.iter().filter(|other| **other != name).cloned().collect();
        mended.extend(d.related.iter().map(|other| (other.clone(), name.to_string())));
    }
    d.fixes = fixes.into_iter().map(|f| f.fix).collect();
}

/// Take out of `red` those that the fix of another one mends, and say so of each.
fn drop_mended(
    red: &mut Vec<usize>,
    before: &[CheckResult],
    results: &mut [CheckResult],
    mended: &BTreeMap<String, String>,
) {
    red.retain(|i| match (mended.get(&before[*i].name), &mut results[*i].diag) {
        (Some(first), Some(d)) => {
            also_mended(d, first);
            false
        }
        _ => true,
    });
}

/// Say of a red check that the first fix of another one mends it.
fn also_mended(d: &mut Diag, first: &str) {
    let note = format!("the first fix of {first} mends this too");
    if !d.notes.contains(&note) {
        d.notes.push(note);
    }
}

/// A check that is wrong of itself, the first with its cause.
fn is_mendable(report: &[CheckResult], i: usize) -> bool {
    let Some(d) = report[i].diag.as_ref().filter(|_| report[i].status == Status::Fail) else { return false };
    let mut earlier = report[..i].iter().filter_map(|c| c.diag.as_ref());
    d.code != "E-GEN" && d.limit.is_none() && !earlier.any(|e| d.has_the_cause_of(e))
}
