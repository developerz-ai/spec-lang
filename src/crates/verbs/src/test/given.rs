//! Where a law could start when every call of a rule it traces was refused: at the end of a test of the program, which is
//! a world that somebody has led to. Each is tried, and offered only where the rule lets a call in.

use super::choice::all;
use super::trial::{ALLOWED, Trial};
use crate::{Loaded, Project};
use spec_lang_cache::Store;
use spec_lang_diag::Edit;
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use spec_lang_testing::{Calls, CheckResult, Config, Evidence, Status, Stops};
use spec_lang_types::Checked;
use spec_lang_wire::{Json, Object};
use std::collections::BTreeSet;

/// More tests than so many are not tried for one law.
const TESTS: usize = 24;
/// Evaluation steps after which no other law gets an answer, with what it takes to load the programs.
const WORK: u64 = 60_000_000;

/// A law, and the rules that refused every call of its traces: their places among those it names.
#[derive(Clone)]
pub(super) struct Thin {
    pub(super) law: LawId,
    pub(super) dead: Vec<usize>,
}

/// What came of the tests that were tried for a law.
pub(super) enum Came {
    Start(Start),
    /// From the end of none of so many is a call let in.
    None {
        tried: usize,
    },
}

/// A test whose end is a better start.
pub(super) struct Start {
    test: String,
    /// Of each of the dead rules how many calls were let in there, and how many made.
    let_in: Vec<(u32, u32)>,
    /// A trace from there breaks the law.
    pub(super) is_false: bool,
}

impl Start {
    /// `(12, 340)`: of 340 calls of the rule 12 were let in. `None` where it refuses every call there too.
    pub(super) fn of(&self, dead: usize) -> Option<(u32, u32)> {
        self.let_in.get(dead).copied().filter(|(accepted, _)| *accepted > 0)
    }

    pub(super) fn test(&self) -> &str {
        &self.test
    }

    /// The `@given` of the law that says so.
    pub(super) fn edit(&self, law: &LawDecl) -> Edit {
        given(law, &self.test)
    }
}

/// `@given(test)` on a law: before it, or in the place of the one test it names already.
fn given(law: &LawDecl, test: &str) -> Edit {
    match &law.given[..] {
        [Given::Test { span, .. }] => Edit { span: *span, text: test.to_string() },
        _ => {
            let at = law.info.span;
            Edit { span: Span::new(at.file, at.lo, at.lo), text: format!("@given({test})\n") }
        }
    }
}

/// A better start for each of these laws; `None` for one that nobody looked at.
pub(super) fn starts(
    project: &Project,
    loaded: &Loaded<Checked>,
    config: Config,
    store: &Store,
    thin: &[Thin],
    stops: Stops<'_>,
) -> Vec<Option<Came>> {
    if thin.is_empty() {
        return Vec::new();
    }
    let p = &loaded.program.prog;
    let (index, written) = (loaded.index(), loaded.index().program().hash);
    let settings = format!("{:?}", Config { jobs: 1, digests: false, ..config });
    let mut from = vec![b"starts".as_slice(), settings.as_bytes(), &written.0];
    from.extend(index.decls.iter().map(|d| d.id.as_bytes()));
    let asked = thin.iter().map(|t| format!("{} {:?}", p.qualified(&p.law(t.law).info), t.dead)).collect::<Vec<_>>();
    from.push(b"");
    from.extend(asked.iter().map(String::as_bytes));
    if let Some(known) = store.known(&from) {
        return known.as_arr().unwrap_or_default().iter().map(Came::read).collect();
    }
    let came = look_for(&Trial::of(project, loaded, config, store), thin, stops);
    // Whoever has ended the search has no answer to keep.
    if !stops() {
        store.keep(&from, came.iter().map(|c| c.as_ref().map(Came::json)).collect::<Json>());
    }
    came
}

/// What there is for each of the laws, in their order.
fn look_for(trial: &Trial<'_>, thin: &[Thin], stops: Stops<'_>) -> Vec<Option<Came>> {
    let p = &trial.base.program.prog;
    let (mut came, mut work, mut last) = (Vec::new(), 0, None);
    // The laws that no test was a start for, and how many were tried.
    let mut in_vain: Vec<(&Thin, usize)> = Vec::new();
    for t in thin {
        let known = in_vain.iter().find(|(wider, _)| does_no_more(p, t, wider)).map(|(_, tried)| *tried);
        let one = match known {
            Some(tried) => Some(Came::None { tried }),
            None => (work < WORK && !stops()).then(|| look(trial, t, &mut last, &mut work)),
        };
        if let (None, Some(Came::None { tried: tried @ 1.. })) = (known, &one) {
            in_vain.push((t, *tried));
        }
        came.push(one);
    }
    came
}

/// Whether the traces of `t` do nothing from the end of a test that those of `wider` do not: they call no rule that the
/// others do not call, and lack none that the others do not lack. Where each of the two starts now is no matter, for from
/// there it has been asked, and in vain.
fn does_no_more(p: &Program, t: &Thin, wider: &Thin) -> bool {
    let (law, other) = (p.law(t.law), p.law(wider.law));
    let calls = |law: &LawDecl| law.traces().flat_map(|(_, set)| set.rules.clone()).collect::<BTreeSet<RuleId>>();
    let lacks = |t: &Thin| {
        let named = p.law(t.law).trace().map(|(_, set)| &set.rules[..]).unwrap_or_default();
        t.dead.iter().filter_map(|i| named.get(*i).copied()).collect::<BTreeSet<RuleId>>()
    };
    let can_start_elsewhere = matches!(law.given[..], [] | [Given::Test { .. }]);
    can_start_elsewhere
        && law.info.module == other.info.module
        && calls(law).is_subset(&calls(other))
        && lacks(t).is_subset(&lacks(wider))
}

/// The best of the tests for one law. `last` is the one that was it for the law before.
fn look(trial: &Trial<'_>, t: &Thin, last: &mut Option<TestId>, work: &mut u64) -> Came {
    let p = &trial.base.program.prog;
    let law = p.law(t.law);
    // What else its `@given` says would have to agree with the test.
    let named = match law.given[..] {
        [] => None,
        [Given::Test { test, .. }] => Some(test),
        _ => return Came::None { tried: 0 },
    };
    let can_be = |d: DeclRef| match d {
        DeclRef::Test(id) if p.test(id).params.is_empty() && Some(id) != named => {
            Some((id, p.name_in(law.info.module, d)?))
        }
        _ => None,
    };
    let mut tests: Vec<(TestId, String)> = p.own().filter_map(can_be).take(TESTS).collect();
    tests.sort_by_key(|(id, _)| Some(*id) != *last);
    let tried = tests.len();
    let few = Config { traces: trial.config.traces.div_ceil(10), ..trial.config };
    let mut best: Option<(TestId, Start)> = None;
    // Alone first: the laws of a program often lack the same world.
    let alone = usize::from(last.is_some()).min(tried);
    let (first, rest) = tests.split_at(alone);
    for lot in [first, rest] {
        let judged = Trial::each(lot, trial.jobs, |(id, test)| (*id, from_the_end(trial, t, test, few)));
        for (id, (start, took)) in judged {
            *work += took;
            let Some(start) = start.filter(|s| s.worth() > (0, false, 0)) else { continue };
            if best.as_ref().is_none_or(|(_, b)| b.worth() < start.worth()) {
                best = Some((id, start));
            }
        }
        if best.as_ref().is_some_and(|(_, b)| b.worth().0 == t.dead.len()) {
            break;
        }
    }
    let Some((id, start)) = best else { return Came::None { tried } };
    // What it says of the law it says of all the traces.
    let (all, took) = from_the_end(trial, t, &start.test, trial.config);
    *work += took;
    *last = Some(id);
    Came::Start(all.unwrap_or(start))
}

/// The law asked of traces from the end of `test`. `None` where that is no start for it, or it has no answer there.
fn from_the_end(trial: &Trial<'_>, t: &Thin, test: &str, config: Config) -> (Option<Start>, u64) {
    let law = trial.base.program.prog.law(t.law);
    let Some(there) = trial.with(&given(law, test)) else { return (None, trial.loading) };
    let q = &there.program.prog;
    let name = trial.base.program.prog.qualified(&law.info);
    let mut runs = trial.runs(&there, config, ALLOWED);
    let result = all(&there).into_iter().find(|c| c.name(q) == name).map(|c| runs.check(c));
    (result.and_then(|r| start(t, test, &r)), runs.steps() + trial.loading)
}

fn start(t: &Thin, test: &str, result: &CheckResult) -> Option<Start> {
    let is_false = match (&result.status, &result.diag) {
        (Status::Pass, _) => false,
        (_, Some(d)) if d.code == "F-LAW" => true,
        _ => return None,
    };
    let Evidence::Traces(traces) = &result.evidence else { return None };
    let counted = |c: &Calls| (c.accepted, c.accepted + c.refused.iter().sum::<u32>());
    let let_in = t.dead.iter().map(|i| traces.calls.get(*i).map(counted).unwrap_or_default()).collect();
    Some(Start { test: test.to_string(), let_in, is_false })
}

impl Start {
    /// The most of the rules let somebody in; a trace that breaks the law says more than any that does not; then the most
    /// calls.
    fn worth(&self) -> (usize, bool, u32) {
        let accepted = self.let_in.iter().map(|(accepted, _)| *accepted);
        let rules = accepted.clone().filter(|n| *n > 0).count();
        (rules, rules > 0 && self.is_false, accepted.sum())
    }
}

impl Came {
    fn json(&self) -> Json {
        match self {
            Came::None { tried } => Object::new().set("tried", *tried).into(),
            Came::Start(s) => {
                let let_in = s.let_in.iter().map(|(a, of)| vec![*a, *of]).collect::<Json>();
                Object::new().set("test", &s.test).set("letIn", let_in).set("isFalse", s.is_false).into()
            }
        }
    }

    fn read(j: &Json) -> Option<Came> {
        let number = |j: &Json| j.as_int().and_then(|n| u32::try_from(n).ok());
        if let Some(tried) = j.get("tried") {
            return Some(Came::None { tried: number(tried)? as usize });
        }
        let pair = |j: &Json| if let [a, of] = j.as_arr()? { Some((number(a)?, number(of)?)) } else { None };
        Some(Came::Start(Start {
            test: j.get("test")?.as_str()?.to_string(),
            let_in: j.get("letIn")?.as_arr()?.iter().map(pair).collect::<Option<_>>()?,
            is_false: j.get("isFalse")?.as_bool()?,
        }))
    }
}

#[cfg(test)]
#[allow(clippy::panic, clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::Overlay;
    use crate::test::vacuous::thin;
    use spec_lang_testing::Runner;
    use spec_lang_wire::Scratch;
    use std::sync::atomic::Ordering;

    /// `open` lets nobody in, `begin` only where `full` ends: no trace fills forty seats.
    const PROGRAM: &str = "type Seat = 1..=40;
state sold: Map[Seat, Bool];
state level: Int = 0;
@guard(x * 2 > 10 and x < 3 else Never)
rule open(x: 0..=9) = { level = x; }
@guard(sold.size == 40 else NotFull)
rule begin() = { sold = Map(); }
rule sell(n: Seat) = { sold[n] = true; }
rule leave() = { level = 0; }
test one = { sell(1); }
test full = { for n in 1..=40 { sell(n); } }
law wide(t: Trace[open | sell]) = t.states.all(w => w.sold.size <= 40);
law narrow(t: Trace[open]) = t.states.all(w => w.sold.size <= 40);
@given(one)
law from_a_test(t: Trace[sell | open]) = t.states.all(w => w.sold.size <= 40);
law wider(t: Trace[open | sell | leave]) = t.states.all(w => w.sold.size <= 40);
law of_both(t: Trace[open | begin]) = t.states.all(w => w.sold.size <= 40);
";

    /// How many tests were tried in vain for each of these laws, and how often a program was asked for all of them.
    fn looked(laws: &[&str]) -> (Vec<Option<usize>>, u32) {
        let dir = Scratch::new(&format!("starts-{}", laws.join("-"))).unwrap();
        std::fs::write(dir.join("m.slg"), PROGRAM).unwrap();
        let project = Project::open(&dir).unwrap();
        let loaded = project.check(&Overlay::new()).unwrap_or_else(|e| panic!("{:?}", e.errors()));
        let p = &loaded.program.prog;
        let trial = Trial::of(&project, &loaded, Config::default(), &Store::Off);
        let mut runner = Runner::new(&loaded.program, trial.config);
        let thin = laws.iter().map(|name| {
            let check = all(&loaded).into_iter().find(|c| c.name(p) == format!("m.{name}")).unwrap();
            thin(check, &runner.check(check).check).unwrap()
        });
        let came = look_for(&trial, &thin.collect::<Vec<_>>(), &|| false);
        let vain = |c: Option<Came>| match c.unwrap() {
            Came::None { tried } => Some(tried),
            Came::Start(_) => None,
        };
        (came.into_iter().map(vain).collect(), u32::try_from(trial.begun.load(Ordering::Relaxed)).unwrap())
    }

    /// Many laws lack the same call as a rule, for one rule refuses everybody. The tests are tried for one of them.
    #[test]
    fn a_start_that_is_not_there_is_looked_for_once() {
        assert_eq!(looked(&["wide"]), (vec![Some(2)], 2));
        assert_eq!(looked(&["wide", "narrow", "from_a_test"]), (vec![Some(2); 3], 2));
    }

    /// A law that calls another rule, or lacks another one, may find what the first did not.
    #[test]
    fn a_law_that_can_do_more_is_looked_at() {
        assert_eq!(looked(&["narrow", "wide"]), (vec![Some(2); 2], 4));
        assert_eq!(looked(&["wide", "wider"]), (vec![Some(2); 2], 4));
        // One of the two tests lets `begin` in, and is asked again with all the traces.
        assert_eq!(looked(&["wide", "of_both"]), (vec![Some(2), None], 2 + 2 + 1));
    }
}
