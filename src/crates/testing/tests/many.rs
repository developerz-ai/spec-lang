//! All checks on one pool of threads ([`Runner::many`]) against one after another ([`run_all`]): each is told once, and is
//! judged the same.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_ir::load_sources;
use spec_lang_testing::{CheckResult, Config, Runner, Status, Stops, checks, run_all};
use spec_lang_types::Checked;
use std::sync::atomic::{AtomicU32, Ordering};

const FEW: Config = Config {
    seed: 0,
    runs: 20,
    traces: 20,
    steps: 6,
    prefix: 2,
    reached_only: false,
    verdict_only: false,
    jobs: 1,
    closures_after: Some(12),
    digests: true,
};

/// Green and red of every kind: rows, tests that start from the end of another, one that a hole blocks, properties and
/// laws that hold, that break early and late, and one that has no run, for its start cannot be built.
const PROGRAM: &str = "
state level: Int = 0;
@guard(level + by <= 30 else Full)
rule fill(by: 1..=9) = { level = level + by; }
rule drain() = { level = 0; }
@cases(1 -> 2, 2 -> 5)
fn next(n: Int) -> Int = n + 1;
test filled = { fill(9); }
@given(filled)
test twice = { fill(9); assert level == 18; }
test wrong = { fill(9); assert level == 8; }
@given(wrong)
test after_wrong = { drain(); }
test open = { assert ?how; }
test sums(a: 0..=99, b: 0..=99) = { assert a + b == b + a; }
test differs(a: 0..=99) = { assert a mod 9 != 7; }
test never(a: 0..=99) = { assert a > 99; }
law fits(t: Trace[fill | drain]) = t.states.all(w => w.level <= 30);
law low(t: Trace[fill | drain]) = t.states.all(w => w.level <= 20);
law still(t: Trace[fill | drain]) = t.steps.all(s => s.after.level == s.before.level);
@given(wrong)
law nowhere(t: Trace[fill | drain]) = t.states.all(w => w.level <= 30);
law adds(n: 0..=99, m: 0..=99) = n + m >= n;
law grows(n: 0..=99) = n + 1 > n;
";

fn program() -> Checked {
    let loaded = load_sources(vec![("m".into(), "m.slg".into(), PROGRAM.into())]);
    Checked::typed(loaded.unwrap_or_else(|f| panic!("{}", f.render()))).unwrap()
}

/// All that is said of a check but its time. The steps of a red one hang on the threads.
fn said(c: &CheckResult) -> String {
    let took = (c.status == Status::Pass).then_some(c.took);
    let CheckResult { name, status, evidence, diag, digest, unmet, vacuous, pending, .. } = c;
    format!("{name}: {status:?} {evidence} {diag:?} {digest:?} {took:?} {unmet:?} {vacuous} {pending:?}")
}

fn alone(p: &Checked) -> Vec<(usize, String)> {
    run_all(p, FEW).checks.iter().map(said).enumerate().collect()
}

/// What is told of the checks, by their places.
fn many(p: &Checked, jobs: usize, stops: Stops<'_>) -> Vec<(usize, String)> {
    let mut told = Vec::new();
    let mut runner = Runner::new(p, Config { jobs, ..FEW });
    runner.many(&checks(&p.prog), stops, &mut |at, judged| told.push((at, said(&judged.check))));
    told.sort();
    told
}

#[test]
fn each_check_is_told_once_and_judged_as_when_it_runs_alone() {
    let p = program();
    let alone = alone(&p);
    let green = alone.iter().filter(|(_, c)| c.contains(": Pass ")).count();
    assert_eq!((alone.len(), green), (16, 7), "{alone:#?}");
    for jobs in [1, 2, 8] {
        assert_eq!(many(&p, jobs, &|| false), alone, "{jobs} threads");
    }
}

#[test]
fn a_run_that_is_stopped_tells_no_check_twice_and_none_that_had_not_ended() {
    let p = program();
    let alone = alone(&p);
    for jobs in [1, 2, 8] {
        for after in [0, 1, 7, 40] {
            let asked = AtomicU32::new(0);
            let told = many(&p, jobs, &|| asked.fetch_add(1, Ordering::Relaxed) >= after);
            assert!(told.is_sorted_by(|a, b| a.0 < b.0), "{jobs} threads, stopped after {after}: {told:#?}");
            assert!(told.iter().all(|c| alone.contains(c)), "{jobs} threads, stopped after {after}: {told:#?}");
            // The first run is that of a check with no other; four of the checks take twenty each.
            assert_eq!(told.is_empty(), after == 0, "{jobs} threads, stopped after {after}");
            assert!(told.len() <= after as usize && told.len() < alone.len(), "{jobs} threads, stopped after {after}");
        }
    }
}
