//! What would make a red check green. Nothing is offered that was not run: a fix is an edit with which the program
//! loads, the check passes, and no check fails that passed before.
//!
//! The edits are the ones of [`spec_lang_mutate::repairs`]: one sign, number, name or order for another, in a `fn` or
//! `rule` the check reaches. What they do to the promises of the program nobody has asked, so each is `unknown`.

mod local;
mod mending;

pub(crate) use local::localised;

use crate::test::{ALLOWED, Trial, is_red};
use crate::{Loaded, Project};
use mending::Mending;
use spec_lang_cache::Store;
use spec_lang_diag::contract::Cost;
use spec_lang_testing::{Allowance, Check, CheckResult, Config, Status, checks};
use spec_lang_types::Checked;
use std::collections::{BTreeMap, BTreeSet};

/// Red checks that are given fixes: the first of a report, one a cause.
const CHECKS: usize = 3;
/// They are tried so many at a time, whatever the threads: after each lot the search may end.
const LOT: usize = 8;
/// Evaluation steps after which no other lot is begun.
const STEPS: u64 = 20_000_000;
/// What the check may take with one edit, and what all the others may.
const ONE: Allowance = Allowance { together: 5_000_000, ..ALLOWED };
const OTHERS: Allowance = Allowance { together: 20_000_000, ..ALLOWED };

/// Where a mend is looked for.
#[derive(Clone, Copy, Debug)]
pub enum Among<'a> {
    /// In all that a red check came to: up to three.
    All,
    /// In the declarations of these names, which somebody has just changed: the first that holds. It takes a part of
    /// what the checks themselves take.
    Changed(&'a [String]),
}

/// Put into the diagnostic of each of the first red checks of `results` the edits that mend it. They are of the program
/// `loaded`, all of its checks or some: one that is not among them and turns red with an edit was green, for all that
/// is known.
pub fn repair(
    project: &Project,
    loaded: &Loaded<Checked>,
    results: &mut [CheckResult],
    among: Among<'_>,
    config: Config,
    store: &Store,
) {
    let p = &loaded.program.prog;
    let before = results.to_vec();
    let mut red = (0..before.len()).filter(|i| is_mendable(&before, *i)).peekable();
    if red.peek().is_none() {
        return;
    }
    let trial = Trial::of(project, loaded, config, store);
    let red_before: BTreeSet<&str> = before.iter().filter(|c| is_red(c)).map(|c| c.name.as_str()).collect();
    let all: BTreeMap<String, Check> = checks(p).into_iter().map(|c| (c.name(p), c)).collect();
    // What the first fix of an earlier check mends too, by that check.
    let mut mended: BTreeMap<String, String> = BTreeMap::new();
    let mut tried = 0;
    for i in red {
        let name = &before[i].name;
        let (Some(check), Some(d)) = (all.get(name), &mut results[i].diag) else { continue };
        if let Some(first) = mended.get(name) {
            let note = format!("the first fix of {first} mends this too");
            if !d.notes.contains(&note) {
                d.notes.push(note);
            }
            continue;
        }
        if tried == CHECKS {
            continue;
        }
        tried += 1;
        let mending = Mending::of(&trial, *check, &red_before);
        let (fixes, cost) = mending.fixes(among, config.jobs);
        if let Some(first) = fixes.first() {
            d.related = first.mends.iter().filter(|other| *other != name).cloned().collect();
            mended.extend(d.related.iter().map(|other| (other.clone(), name.clone())));
        }
        d.refused = mending.tempting(d);
        d.fixes = fixes.into_iter().map(|f| f.fix).collect();
        d.cost = Some(cost).filter(|c| *c != Cost::default());
    }
}

/// A check that is wrong of itself, the first with its cause.
fn is_mendable(report: &[CheckResult], i: usize) -> bool {
    let Some(d) = report[i].diag.as_ref().filter(|_| report[i].status == Status::Fail) else { return false };
    let mut earlier = report[..i].iter().filter_map(|c| c.diag.as_ref());
    d.code != "E-GEN" && !earlier.any(|e| d.has_the_cause_of(e))
}
