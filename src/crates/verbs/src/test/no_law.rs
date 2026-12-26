//! The rules of a green program that only its tests run. A law that leaves a rule out is green whatever that rule does, and
//! nothing else says so.

use super::Suite;
use super::reads::Reads;
use spec_lang_cache::Tested;
use spec_lang_ir::laws::without_a_law;
use spec_lang_ir::{DeclRef, RuleId, StateId};
use std::collections::BTreeSet;

/// More names than so many are counted.
const NAMED: usize = 5;

impl Suite {
    /// Of a run of every check that is green: the rules that no law runs, with what each writes.
    fn no_law(&self, tested: &Tested) -> Vec<(RuleId, BTreeSet<StateId>)> {
        if self.is_whole_and_green(tested) { without_a_law(&self.loaded.program.prog) } else { Vec::new() }
    }

    /// Every check ran, and is green: what the checks leave out is told no sooner.
    pub(super) fn is_whole_and_green(&self, tested: &Tested) -> bool {
        tested.report.green() && self.not_chosen(tested) == 0
    }

    /// Their names.
    pub(super) fn rules_without_a_law(&self, tested: &Tested) -> Vec<String> {
        let p = &self.loaded.program.prog;
        self.no_law(tested).into_iter().map(|(r, _)| p.qualified(&p.rule(r).info)).collect()
    }

    /// The same as a line for a person, `None` where there is no such rule.
    pub fn without_a_law(&self, tested: &Tested) -> Option<String> {
        let p = &self.loaded.program.prog;
        let rules = self.no_law(tested);
        let all = names(rules.iter().map(|(r, _)| format!("`{}`", p.qualified(&p.rule(*r).info))), NAMED)?;
        let states = self.traced(rules.into_iter().take(NAMED).map(|(_, writes)| writes).collect());
        let states: Vec<&str> = states.iter().map(|s| p.state(*s).info.name.as_str()).collect();
        let written = states.iter().map(|s| format!("`{s}`")).collect::<Vec<_>>().join(" or ");
        Some(format!(
            "no law runs {all}: only a test can turn red for it. A law over `Trace[{}]` runs every rule that writes \
             {written}",
            states.join(" | ")
        ))
    }

    /// Few states, so that each of these rules, of which it says what they write, writes one: one that a law asks about
    /// already, where it writes such a one.
    fn traced(&self, mut writes: Vec<BTreeSet<StateId>>) -> BTreeSet<StateId> {
        let program = &self.loaded.program;
        let reads = Reads::of(program);
        let laws = reads.own.iter().filter_map(|d| if let DeclRef::Law(l) = d { Some(*l) } else { None });
        let asked: BTreeSet<StateId> = laws.flat_map(|l| reads.by(l)).collect();
        for of in &mut writes {
            if !of.is_disjoint(&asked) {
                of.retain(|s| asked.contains(s));
            }
        }
        let mut out = BTreeSet::new();
        loop {
            let all: BTreeSet<StateId> = writes.iter().flatten().copied().collect();
            let rules = |s: &StateId| writes.iter().filter(|of| of.contains(s)).count();
            // The first of those that most rules write.
            let Some(most) = all.into_iter().rev().max_by_key(rules) else { return out };
            out.insert(most);
            writes.retain(|of| !of.contains(&most));
        }
    }
}

/// The first `most` of them, and how many more there are; `None` for none.
pub(super) fn names(all: impl ExactSizeIterator<Item = String>, most: usize) -> Option<String> {
    let more = all.len().saturating_sub(most);
    let first = all.take(most).collect::<Vec<_>>().join(", ");
    let first = Some(first).filter(|first| !first.is_empty())?;
    Some(if more > 0 { format!("{first} and {more} more") } else { first })
}
