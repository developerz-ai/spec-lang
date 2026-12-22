//! What would make a red check green. Nothing is offered that was not run: a fix is an edit with which the program
//! loads, the check passes, and no check fails that passed before.
//!
//! The edits are the ones of [`spec_lang_mutate::repairs`]: one sign, number, name or order for another, in a `fn` or
//! `rule` the check reaches. What they do to the promises of the program nobody has asked, so each is `unknown`.

use crate::test::{ALLOWED, Trial, is_red, like};
use crate::{Loaded, Project};
use spec_lang_cache::{self as runs, Runs, Store};
use spec_lang_diag::contract::{self, Cost, Effect, Fix};
use spec_lang_diag::{Diag, Edit};
use spec_lang_ir::DeclRef;
use spec_lang_mutate::{Mutant, Op, repairs, wanted};
use spec_lang_testing::{Allowance, Check, CheckResult, Config, Runner, Status, checks};
use spec_lang_types::Checked;
use std::collections::{BTreeMap, BTreeSet};

/// Red checks that are given fixes: the first of a report, one a cause.
const CHECKS: usize = 3;
/// Fixes offered for one.
const FIXES: usize = 3;
/// Edits with which the check itself passes that are held against the other checks.
const HELD: usize = 6;
/// Edits that are tried for one red check.
const EDITS: usize = 64;
/// They are tried so many at a time, whatever the threads: after each lot the search may end.
const LOT: usize = 8;
/// Evaluation steps after which no other lot is begun.
const STEPS: u64 = 20_000_000;
/// What the check may take with one edit, and what all the others may.
const ONE: Allowance = Allowance { together: 5_000_000, ..ALLOWED };
const OTHERS: Allowance = Allowance { together: 20_000_000, ..ALLOWED };

/// Put into the diagnostic of each of the first red checks of `results` the edits that mend it. They are of the program
/// `loaded`, all of its checks or some: one that is not among them and turns red with an edit was green, for all that
/// is known.
pub fn repair(project: &Project, loaded: &Loaded<Checked>, results: &mut [CheckResult], config: Config, store: &Store) {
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
            d.notes.push(format!("the first fix of {first} mends this too"));
            continue;
        }
        if tried == CHECKS {
            continue;
        }
        tried += 1;
        let mut unchanged = trial.runs(loaded, false, ONE);
        unchanged.check(*check);
        let one = like(&unchanged, ONE);
        let mending = Mending { trial: &trial, check: *check, one, red_before: &red_before };
        let (fixes, cost) = mending.fixes(config.jobs);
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

/// A fix, and the checks that were red and are not with it.
struct Mended {
    fix: Fix,
    mends: Vec<String>,
}

struct Mending<'a> {
    trial: &'a Trial<'a>,
    check: Check,
    /// What it may take with one edit.
    one: Allowance,
    /// The checks that may be red with an edit, because they are without it.
    red_before: &'a BTreeSet<&'a str>,
}

impl Mending<'_> {
    /// The fixes, those first after which the most is green, and what it took to find them.
    fn fixes(&self, jobs: usize) -> (Vec<Mended>, Cost) {
        let edits = self.edits();
        let mut cost = Cost::default();
        let mut held = Vec::new();
        let mut tried = 0;
        for lot in edits[..edits.len().min(EDITS)].chunks(LOT) {
            if held.len() >= HELD || cost.steps >= STEPS {
                break;
            }
            tried += lot.len();
            for (m, (mends, ran)) in lot.iter().zip(Trial::each(lot, jobs, |m| self.mends(m))) {
                ran.add_to(&mut cost, !mends);
                held.extend(mends.then_some(m));
            }
        }
        cost.untried = u32::try_from(edits.len() - tried).unwrap_or(u32::MAX);
        let mut fixes: Vec<Mended> = Vec::new();
        for (fix, ran) in Trial::each(&held, jobs, |m| self.fix(m)) {
            ran.add_to(&mut cost, fix.is_none());
            fixes.extend(fix);
        }
        fixes.sort_by_key(|f| std::cmp::Reverse(f.fix.checked.green));
        fixes.truncate(FIXES);
        (fixes, cost)
    }

    /// The edits of all that the check reaches, what it names itself first.
    fn edits(&self) -> Vec<Mutant> {
        let (index, p) = (self.trial.base.index(), &self.trial.base.program.prog);
        let is_own = |d: &DeclRef| p.module(p.info(*d).module).library.is_none();
        let reached = index.reached(&[self.check.decl()]).into_iter().map(|e| e.r);
        reached.filter(is_own).flat_map(|d| repairs(p, d)).collect()
    }

    /// Whether the check passes with the edit.
    fn mends(&self, m: &Mutant) -> (bool, Spent) {
        let nothing = (false, Spent::default());
        let Some(mended) = self.trial.load(m) else { return nothing };
        let p = &mended.program.prog;
        let name = self.check.name(&self.trial.base.program.prog);
        let Some(check) = checks(p).into_iter().find(|c| c.name(p) == name) else { return nothing };
        let mut runs = self.trial.runs(&mended, false, self.one);
        (runs.check(check).status == Status::Pass, Spent::of(&runs))
    }

    /// Whether a law holds of the program with the edit because a rule that let somebody call it refuses everybody now.
    fn does_less(&self, mended: &Loaded<Checked>) -> bool {
        let Check::Law(l) = self.check else { return false };
        // The edit is inside a body, so the tables are the same.
        let accepts =
            |loaded: &Loaded<Checked>| Runner::allowed(&loaded.program, self.trial.config, self.one).accepts(l);
        !accepts(self.trial.base).is_subset(&accepts(mended))
    }

    /// The edit as a fix, unless it breaks something that held.
    fn fix(&self, m: &Mutant) -> (Option<Mended>, Spent) {
        let Some(mended) = self.trial.load(m) else { return (None, Spent::default()) };
        let q = &mended.program.prog;
        let mut runs = self.trial.runs(&mended, false, OTHERS);
        if self.does_less(&mended) {
            return (None, Spent::default());
        }
        let (mut checked, mut mends) = (contract::Checked::default(), Vec::new());
        for check in self.trial.touched(&mended) {
            let result = runs.check(check);
            if !is_red(&result) {
                checked.green += 1;
                mends.extend(Some(result.name).filter(|name| self.red_before.contains(name.as_str())));
            } else if self.red_before.contains(result.name.as_str()) {
                checked.red += 1;
            } else {
                return (None, Spent::of(&runs));
            }
        }
        let p = &self.trial.base.program.prog;
        let fix = Fix {
            does: format!("`{}` for `{}` in {}", m.text, m.was(p), q.qualified(q.info(m.decl))),
            edits: vec![Edit { span: m.span, text: m.text.clone() }],
            effect: Effect::Unknown,
            checked,
        };
        (Some(Mended { fix, mends }), Spent::of(&runs))
    }
}

impl Mending<'_> {
    /// To ask for what the program gives turns a check green as well, and says that the program was right.
    fn tempting(&self, d: &Diag) -> Option<Fix> {
        let p = &self.trial.base.program.prog;
        let wanted = wanted(p, self.check.decl(), d.span?)?;
        let m = Mutant { op: Op::Denial, decl: self.check.decl(), span: wanted, text: d.found.clone()? };
        self.mends(&m).0.then(|| Fix {
            does: format!("the example asks for `{}`", m.text),
            edits: vec![Edit { span: m.span, text: m.text.clone() }],
            effect: Effect::Weakens,
            checked: contract::Checked { green: 1, ..contract::Checked::default() },
        })
    }
}

/// What it took to try one edit.
#[derive(Clone, Copy, Debug, Default)]
struct Spent {
    checks: runs::Cost,
    steps: u64,
}

impl Spent {
    fn of(runs: &Runs<'_>) -> Spent {
        Spent { checks: runs.cost, steps: runs.steps() }
    }

    fn add_to(self, cost: &mut Cost, dropped: bool) {
        cost.ran += self.checks.ran;
        cost.cached += self.checks.cached;
        cost.steps += self.steps;
        cost.dropped += u32::from(dropped);
    }
}
