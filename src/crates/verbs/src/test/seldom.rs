//! The rules of a green program that its laws hardly saw do anything: a trace called them, and nearly always they refused.

use super::Suite;
use super::no_law::names;
use spec_lang_cache::Tested;
use spec_lang_ir::RuleId;
use spec_lang_ir::laws::called;
use spec_lang_testing::{Check, Evidence, Status, checks};
use spec_lang_wire::Object;
use std::collections::BTreeMap;

/// A rule that some law saw accepted so often is looked at, in however many traces.
const ENOUGH: u32 = 200;
/// More rules than so many are counted.
const NAMED: usize = 3;

/// How often a rule was accepted in the traces of the law that saw it most.
#[derive(Clone, Copy, Debug)]
struct Seen {
    accepted: u32,
    traces: u32,
}

impl Seen {
    /// Tenths of a call in one trace, rounded down.
    fn tenths(self) -> u64 {
        u64::from(self.accepted) * 10 / u64::from(self.traces.max(1))
    }

    /// `0.3`.
    fn often(self) -> String {
        match self.tenths() {
            0 => "less than 0.1".to_string(),
            n => format!("0.{n}"),
        }
    }
}

impl Suite {
    /// The rules that were accepted less than once a trace in every law that calls them, the rarest first. One that
    /// was never accepted has its `E-VACUOUS`.
    fn seldom(&self, tested: &Tested) -> Vec<(RuleId, Seen)> {
        let p = &self.loaded.program.prog;
        if !self.is_whole_and_green(tested) {
            return Vec::new();
        }
        let laws: BTreeMap<String, Check> = checks(p).into_iter().map(|c| (c.name(p), c)).collect();
        let mut seen: BTreeMap<RuleId, Seen> = BTreeMap::new();
        for result in tested.report.checks.iter().filter(|c| c.status == Status::Pass) {
            let (Some(Check::Law(law)), Evidence::Traces(traces)) = (laws.get(&result.name), &result.evidence) else {
                continue;
            };
            let Some((_, set)) = p.law(*law).trace() else { continue };
            let drawn = called(p, set);
            for (r, calls) in set.rules.iter().zip(&traces.calls).filter(|(r, _)| drawn.contains(r)) {
                let now = Seen { accepted: calls.accepted, traces: traces.judged };
                let most = seen.entry(*r).or_insert(now);
                if (now.tenths(), now.accepted) > (most.tenths(), most.accepted) {
                    *most = now;
                }
            }
        }
        let is_seldom = |s: &Seen| s.accepted > 0 && s.accepted < s.traces.min(ENOUGH);
        let mut seldom: Vec<(RuleId, Seen)> = seen.into_iter().filter(|(_, s)| is_seldom(s)).collect();
        seldom.sort_by_key(|(r, s)| (s.tenths(), *r));
        seldom
    }

    /// The same as data.
    pub(super) fn rules_seldom_accepted(&self, tested: &Tested) -> Vec<Object> {
        let p = &self.loaded.program.prog;
        let row = |(r, seen): (RuleId, Seen)| {
            let name = p.qualified(&p.rule(r).info);
            Object::new().set("rule", name).set("accepted", seen.accepted).set("traces", seen.traces)
        };
        self.seldom(tested).into_iter().map(row).collect()
    }

    /// The same as a line for a person, `None` where there is no such rule.
    pub fn seldom_accepted(&self, tested: &Tested) -> Option<String> {
        let p = &self.loaded.program.prog;
        let seldom = self.seldom(tested);
        let said = |(r, seen): &(RuleId, Seen)| format!("`{}` {}", p.qualified(&p.rule(*r).info), seen.often());
        let all = names(seldom.iter().map(said), NAMED)?;
        let of = if seldom.len() == 1 { "it" } else { "them" };
        Some(format!(
            "accepted less than once a trace: {all}. The laws saw little of {of}: `--traces 1000` shows more; \
             `@given(<a test>)` on a law starts it nearer, and then it finds nothing that begins elsewhere"
        ))
    }
}
