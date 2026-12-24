//! The checks of the program with a body at the hole: the short ones first, then what broke another body, then those
//! that draw their cases, with a part of them.

use crate::plan::Whole;
use spec_lang_engine::fill::{Fills, Reached};
use spec_lang_engine::watch::Allowance;
use spec_lang_syntax::Span;
use spec_lang_testing::{Check, CheckResult, Config, Found as Broken, Judged, Kind, Runner, Since, Status};
use spec_lang_types::Checked;
use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::sync::Arc;

/// What one run may take with a body: many bodies are asked, and a test that plays a whole game asks little of one.
pub(crate) const EACH: u64 = 20_000;

/// What broke a body is asked of the next ones, so many of them.
const KEPT: usize = 8;

/// The first so many times that a run comes to the hole are kept.
const TIMES: usize = 6;

/// Whether it is a check without drawn values: one run says all there is.
pub(crate) fn is_quick(c: &Check) -> bool {
    matches!(c.kind(), Kind::Case | Kind::Test)
}

pub(crate) struct Judge<'p> {
    at: Span,
    fills: Arc<Fills>,
    runner: Runner<'p>,
    /// The steps of all runs together.
    most: u64,
    quick: Vec<Quick>,
    drawn: Vec<Check>,
    /// By its check, the last first.
    broke: Vec<(Check, Broken)>,
    /// How often a run of the check came to the hole, at most.
    times: BTreeMap<Check, usize>,
    /// Where they were when they came there more often than any before.
    further: Vec<Reached>,
}

/// A check of one run, how many bodies it has refused, and what it took the last time.
#[derive(Clone, Copy)]
struct Quick {
    check: Check,
    refused: u32,
    steps: u64,
}

impl<'p> Judge<'p> {
    /// `leaning`: the checks that could come to the hole at `at`.
    /// All that runs here takes no more than `most` steps together; a body that is held then against a check does not pass.
    pub(crate) fn new(
        program: &'p Checked,
        (config, most): (Config, u64),
        at: Span,
        fills: Arc<Fills>,
        leaning: &[Check],
    ) -> Self {
        // A tenth of the samples: whoever takes the body runs them all.
        let tenth = |n: u32| n.div_ceil(10);
        let config = Config { runs: tenth(config.runs), traces: tenth(config.traces), ..config };
        let steps = Allowance { together: most, each: EACH };
        let runner = Runner::filled(program, config, steps, fills.clone(), (at, TIMES));
        let (quick, drawn): (Vec<Check>, Vec<Check>) = leaning.iter().partition(|c| is_quick(c));
        let quick = quick.into_iter().map(|check| Quick { check, refused: 0, steps: 0 }).collect();
        Judge { at, fills, runner, most, quick, drawn, broke: Vec::new(), times: BTreeMap::new(), further: Vec::new() }
    }

    pub(crate) fn steps(&self) -> u64 {
        self.runner.steps()
    }

    /// From here on `body` stands at the hole.
    pub(crate) fn put(&mut self, body: Option<&Whole>) {
        self.fills.put(self.at, body.map(|b| b.expr.clone()));
        body.iter().flat_map(|b| &b.asks).for_each(|(at, e)| self.fills.put(*at, Some(e.clone())));
        self.runner.refilled();
    }

    pub(crate) fn passes(&mut self, check: Check) -> bool {
        let result = self.runner.check(check).check;
        self.learn(check);
        result.status == Status::Pass || self.is_unheard(check, &result)
    }

    /// A run that comes to another hole, or to a `foreign` body, says nothing of what stands at this one. One that is
    /// longer than a run may be here says nothing either: whoever takes the body runs the check to its end, and it is
    /// not asked again.
    fn is_unheard(&mut self, check: Check, result: &CheckResult) -> bool {
        if result.status == Status::Blocked {
            return true;
        }
        let ran_out = result.took.longest >= EACH && self.steps() < self.most;
        if ran_out {
            self.quick.retain(|c| c.check != check);
            self.drawn.retain(|c| *c != check);
        }
        ran_out
    }

    fn learn(&mut self, check: Check) {
        let there = self.runner.reached();
        let known = self.times.entry(check).or_insert(1);
        if there.len() > *known {
            self.further.extend(there.iter().skip(*known).cloned());
            *known = there.len();
        }
    }

    /// The runs that a body has brought further than any before it since somebody last asked, and only then.
    pub(crate) fn further(&mut self) -> Vec<Reached> {
        std::mem::take(&mut self.further)
    }

    pub(crate) fn is_further(&self) -> bool {
        !self.further.is_empty()
    }

    /// The first check that does not pass with `body`.
    pub(crate) fn refuses(&mut self, body: &Whole) -> Option<Check> {
        self.put(Some(body));
        // What has refused a body refuses others too, and what is short is soon asked.
        self.quick.sort_by_key(|c| (Reverse(c.refused), c.steps));
        for c in self.quick.clone() {
            let before = self.steps();
            let passes = self.passes(c.check);
            let steps = self.steps() - before;
            if let Some(known) = self.quick.iter_mut().find(|known| known.check == c.check) {
                *known = Quick { steps, refused: known.refused + u32::from(!passes), ..*known };
            }
            if !passes {
                return Some(c.check);
            }
        }
        for (check, broken) in self.broke.clone() {
            let is_broken = self.runner.again(check, broken, Since::Nothing).is_some();
            self.learn(check);
            if is_broken {
                return Some(check);
            }
        }
        for check in self.drawn.clone() {
            let Judged { check: result, found, .. } = self.runner.check(check);
            self.learn(check);
            if result.status != Status::Pass && !self.is_unheard(check, &result) {
                self.broke.splice(..0, found.map(|found| (check, found)));
                self.broke.truncate(KEPT);
                return Some(check);
            }
        }
        None
    }
}
