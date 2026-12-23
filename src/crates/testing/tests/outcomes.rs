//! A check whose runs end differently: one that failed decides, then one that met a hole, then one that met a foreign
//! body, whichever came first and on any number of threads (`world/src/outcome.rs`).

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_ir::load_sources;
use spec_lang_testing::{CheckResult, Config, Status, run_all};
use spec_lang_types::Checked;

/// A statement that ends a run, the code it ends with, and how much that weighs.
type End = (&'static str, &'static str, u8);

const FOREIGN: End = ("native(n);", "B-FOREIGN", 0);
const HOLE: End = ("todo(n);", "F-BLOCKED", 1);
const REFUTED: End = ("k = 1;", "refuted", 2);
const OVERFLOW: End = ("let z = 170141183460469231731687303715884105727 + n + 1;", "E-RUNTIME", 2);
const CLAIM: End = ("small(n + 100);", "E-CLAIM", 2);
const ENDLESS: End = ("while true { }", "E-RUNTIME", 2);

/// A law and a property that meet `low` for about half of their draws and `high` for the others. The first run of each
/// draws the same number whatever the two are, so swapping them swaps which is met first.
fn run(low: End, high: End, jobs: usize) -> Vec<CheckResult> {
    let text = format!(
        "state k: Int = 0;
fn native(n: Int) -> Int = foreign c \"f\";
fn todo(n: Int) -> Int = ?todo;
fn small(n: 0..=99) -> Int = n;
rule act(n: 0..=99) = {{ if n < 50 {{ {} }} else {{ {} }} }}
law still(t: Trace[act]) = t.states.all(w => w.k == 0);
test stays(n: 0..=99) = {{ act(n); assert k == 0; }}",
        low.0, high.0
    );
    let p = load_sources(vec![("m".into(), "m.slg".into(), text)]).unwrap_or_else(|f| panic!("{}", f.render()));
    let p = Checked::typed(p).unwrap();
    // One call a trace, from the initial world.
    run_all(&p, Config { runs: 20, traces: 20, steps: 1, prefix: 0, jobs, ..Config::default() }).checks
}

/// What `run` says when `a` and `b` meet, in both orders and on one thread and on four.
fn meet(a: End, b: End) {
    for (low, high) in [(a, b), (b, a)] {
        let one = run(low, high, 1);
        for (c, on_four) in one.iter().zip(run(low, high, 4)) {
            assert_eq!((c.status, &c.evidence, &c.diag), (on_four.status, &on_four.evidence, &on_four.diag));
            let code = c.diag.as_ref().unwrap().code;
            let what = format!("{} of {} and {}: {code}", c.name, low.1, high.1);
            let heaviest = [a, b].into_iter().filter(|e| e.2 == a.2.max(b.2));
            assert!(
                heaviest.clone().any(|e| e.1 == code || e.1 == "refuted" && ["F-TEST", "F-LAW"].contains(&code)),
                "{what}"
            );
            assert_eq!(c.status, if a.2.max(b.2) == 2 { Status::Fail } else { Status::Blocked }, "{what}");
        }
    }
}

#[test]
fn every_pair_of_ends() {
    let ends = [FOREIGN, HOLE, REFUTED, OVERFLOW, CLAIM];
    for (i, a) in ends.iter().enumerate() {
        ends[i..].iter().for_each(|b| meet(*a, *b));
    }
}

/// A run without an end is a run that failed, and the search stops there: twenty of them would take twenty times as
/// long.
#[test]
fn a_spent_budget_is_a_failure_too() {
    for c in run(FOREIGN, ENDLESS, 1) {
        let d = c.diag.unwrap();
        assert_eq!((c.status, d.code), (Status::Fail, "E-RUNTIME"), "{}", c.name);
        assert!(d.message.contains("budget"), "{}", d.message);
    }
}

/// The counterexample is that of the lowest run that failed, shrunk, as if no run had been blocked.
#[test]
fn a_blocked_run_does_not_take_the_counterexample() {
    for c in run(REFUTED, FOREIGN, 4).iter().chain(&run(FOREIGN, REFUTED, 4)) {
        let said = c.diag.as_ref().unwrap().human(&spec_lang_syntax::SourceMap::new());
        assert!(said.contains("stays(n: ") || said.contains("m.act("), "{said}");
    }
}
