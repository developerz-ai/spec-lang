//! One search for all the red checks that are looked at: a program with an edit is loaded once for them all, and what
//! each of them came to is where the mistake is as a rule.

use super::examples::Examples;
use super::red::Red;
use super::spent::Spent;
use super::{Among, LOT, OTHERS};
use crate::Loaded;
use crate::test::{Trial, is_red};
use spec_lang_diag::Edit;
use spec_lang_diag::contract::{Checked as Counted, Cost, Effect, Fix};
use spec_lang_mutate::Mutant;
use spec_lang_testing::{Config, Stops};
use spec_lang_types::Checked;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

/// A fix, and the checks that were red and are not with it.
#[derive(Clone, Debug)]
pub(super) struct Mended {
    pub(super) fix: Fix,
    pub(super) mends: Vec<String>,
}

/// What a search came to.
pub(super) struct Searched {
    /// Of each red check, those first after which the most is green.
    pub(super) fixes: Vec<Vec<Mended>>,
    pub(super) cost: Cost,
    pub(super) work: u64,
}

pub(super) struct Search<'a> {
    trial: &'a Trial<'a>,
    pub(super) reds: Vec<Red<'a>>,
    examples: Examples,
    /// The checks that may be red with an edit, because they are without it.
    red_before: &'a BTreeSet<&'a str>,
}

/// An edit, and the red checks whose runs it could change.
struct Tried {
    m: Mutant,
    of: Vec<usize>,
}

impl<'a> Search<'a> {
    pub(super) fn of(trial: &'a Trial<'a>, reds: Vec<Red<'a>>, red_before: &'a BTreeSet<&'a str>) -> Self {
        let longest = reds.iter().map(|r| r.steps).max().unwrap_or(0);
        Search { trial, reds, examples: Examples::of(trial, longest), red_before }
    }

    /// Look for edits, up to so many fixes for each check, until so much work is done ([`Spent::work`]).
    pub(super) fn run(&self, among: Among<'_>, mut most_work: u64, jobs: usize, stops: Stops<'_>) -> Searched {
        let edits = self.edits(among);
        let most = if matches!(among, Among::All) { 3 } else { 1 };
        let (mut cost, mut work) = (Cost::default(), 0);
        let mut fixes: Vec<Vec<Mended>> = vec![Vec::new(); self.reds.len()];
        let (mut open, mut has_all) = (edits.len(), false);
        for lot in edits.chunks(LOT) {
            let wanting: Vec<bool> = fixes.iter().map(|f| f.len() < most).collect();
            if !wanting.contains(&true) || work >= most_work || stops() {
                break;
            }
            let mut mending = Vec::new();
            for (t, (mends, ran)) in lot.iter().zip(Trial::each(lot, jobs, |t| self.mends(t, &wanting))) {
                work += ran.work(self.trial);
                ran.add_to(&mut cost, mends.is_empty());
                mending.extend(Some((&t.m, mends)).filter(|(_, mends)| !mends.is_empty()));
            }
            open -= lot.len() - mending.len();
            // To hold the first that mends a check the search may take as much again: a mend that is found and not told
            // helps nobody. A second one says less. One after another, for to hold one can take more than all of the lot.
            for (m, mends) in mending {
                let end = |found: usize| if found == 0 { 2 * most_work } else { most_work };
                let is_wanted = |r: &usize| fixes[*r].len() < most && work < end(fixes[*r].len());
                if !mends.iter().any(is_wanted) || stops() {
                    continue;
                }
                open -= 1;
                let (fix, ran) = self.hold(m, &mends);
                work += ran.work(self.trial);
                ran.add_to(&mut cost, fix.is_none());
                let Some(fix) = fix else { continue };
                mends.iter().for_each(|r| fixes[*r].push(fix.clone()));
            }
            if !has_all && fixes.iter().all(|f| !f.is_empty()) {
                // The others say what else it could be, which is worth as much again.
                (has_all, most_work) = (true, most_work.min(2 * work));
            }
        }
        cost.untried += u32::try_from(open).unwrap_or(u32::MAX);
        for fixes in &mut fixes {
            fixes.sort_by_key(|f| Reverse(f.fix.checked.green));
            fixes.truncate(most);
        }
        Searched { fixes, cost, work }
    }

    /// Every edit once, those first that could change the most of the red checks, and of these the ones that come first
    /// for the first of them.
    fn edits(&self, among: Among<'_>) -> Vec<Tried> {
        let mut edits: Vec<Tried> = Vec::new();
        let mut known: BTreeMap<(u32, u32, u32, String), usize> = BTreeMap::new();
        for (r, red) in self.reds.iter().enumerate() {
            for m in red.edits(among) {
                let at = *known.entry((m.span.file.0, m.span.lo, m.span.hi, m.text.clone())).or_insert(edits.len());
                match edits.get_mut(at) {
                    Some(tried) => tried.of.push(r),
                    None => edits.push(Tried { m, of: vec![r] }),
                }
            }
        }
        edits.sort_by_key(|t| Reverse(t.of.len()));
        edits
    }

    /// The red checks that pass with the edit, of those that want a fix; none when a short example turns red.
    fn mends(&self, t: &Tried, wanting: &[bool]) -> (Vec<usize>, Spent) {
        let mut spent = Spent::load();
        let Some(mended) = self.trial.load(&t.m) else { return (Vec::new(), spent) };
        let (is_refuted, more) = self.examples.refute(self.trial, &t.m, &mended);
        spent.add(&more);
        if is_refuted {
            return (Vec::new(), spent);
        }
        let mut mends = t.of.clone();
        mends.retain(|r| {
            wanting[*r] && {
                let (passes, more) = self.reds[*r].passes(&mended);
                spent.add(&more);
                passes
            }
        });
        (mends, spent)
    }

    /// The edit as a fix of these red checks, unless it breaks something that held.
    fn hold(&self, m: &Mutant, mends: &[usize]) -> (Option<Mended>, Spent) {
        let mut spent = Spent::load();
        let Some(mended) = self.trial.load(m) else { return (None, spent) };
        if mends.iter().any(|r| self.reds[*r].does_less(&mended)) {
            return (None, spent);
        }
        let (held, more) = held_against(self.trial, &mended, self.red_before);
        spent.add(&more);
        let Some((checked, mends)) = held else { return (None, spent) };
        let p = &self.trial.base.program.prog;
        let fix = Fix {
            does: m.does(p),
            edits: vec![Edit { span: m.span, text: m.text.clone() }],
            effect: Effect::Unknown,
            checked,
        };
        (Some(Mended { fix, mends }), spent)
    }
}

/// The checks that could say something else in the program with an edit, counted, and those of them that were red and are
/// green there. `None` where one of them breaks that held.
pub(super) fn held_against(
    trial: &Trial<'_>,
    mended: &Loaded<Checked>,
    red_before: &BTreeSet<&str>,
) -> (Option<(Counted, Vec<String>)>, Spent) {
    let mut runs = trial.runs(mended, few(trial.config), OTHERS);
    // That a red check is green is said to somebody, so it is asked with all its samples.
    let mut all = trial.runs(mended, trial.config, OTHERS);
    let (mut checked, mut green_now, mut breaks) = (Counted::default(), Vec::new(), false);
    for check in trial.touched(mended) {
        let mut result = runs.check(check);
        if !is_red(&result) && red_before.contains(result.name.as_str()) {
            result = all.check(check);
        }
        if !is_red(&result) {
            checked.green += 1;
            green_now.extend(Some(result.name).filter(|name| red_before.contains(name.as_str())));
        } else if red_before.contains(result.name.as_str()) {
            checked.red += 1;
        } else {
            breaks = true;
            break;
        }
    }
    let mut spent = Spent { undecided: breaks && runs.ran_out(), ..Spent::of(&runs) };
    spent.add(&Spent::of(&all));
    ((!breaks).then_some((checked, green_now)), spent)
}

/// What is asked of the checks that an edit is held against: whoever makes it runs them with all their samples.
fn few(config: Config) -> Config {
    let tenth = |n: u32| n.div_ceil(10);
    Config { runs: tenth(config.runs), traces: tenth(config.traces), ..config }
}
