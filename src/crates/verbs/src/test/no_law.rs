//! The rules of a green program that only its tests run. A law that leaves a rule out is green whatever that rule does, and
//! nothing else says so.

use super::Suite;
use spec_lang_cache::Tested;
use spec_lang_ir::laws::without_a_law;
use spec_lang_ir::{RuleId, StateId};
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
        let state = *self.no_law(tested).first()?.1.first()?;
        let state = &self.loaded.program.prog.state(state).info.name;
        let rules = self.rules_without_a_law(tested);
        let all = names(rules.iter().map(|name| format!("`{name}`")), NAMED)?;
        Some(format!(
            "no law runs {all}: only a test can turn red for it. A law over `Trace[{state}]` runs every rule that \
             writes `{state}`"
        ))
    }
}

/// The first `most` of them, and how many more there are; `None` for none.
pub(super) fn names(all: impl ExactSizeIterator<Item = String>, most: usize) -> Option<String> {
    let more = all.len().saturating_sub(most);
    let first = all.take(most).collect::<Vec<_>>().join(", ");
    let first = Some(first).filter(|first| !first.is_empty())?;
    Some(if more > 0 { format!("{first} and {more} more") } else { first })
}
