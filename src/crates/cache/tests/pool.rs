//! All checks of a run share the threads, and whoever asked may stop it: no answer hangs on either.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_cache::{Cache, Store, run_heard};
use spec_lang_ident::{Index, Moves};
use spec_lang_ir::load_sources;
use spec_lang_testing::{Check, CheckResult, Config, Runner, Status, checks};
use spec_lang_types::Checked;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

const FEW: Config = Config {
    seed: 0,
    runs: 20,
    traces: 30,
    steps: 10,
    prefix: 4,
    reached_only: false,
    verdict_only: false,
    jobs: 2,
    closures_after: Some(12),
    digests: true,
};

/// One of every kind of check, green and red: rows, tests that start from each other's end, one whose parent is red, one
/// that a hole blocks, properties and laws, one of which narrows the starts of the others.
const PROGRAM: &str = r#"
state level: Int = 0;
state calls: Int = 0;
@guard(level + by <= 30 else Full)
rule fill(by: 1..=9) = { level = level + by; calls = calls + 1; }
rule drain() = { level = 0; }
@cases(1 -> 2, 2 -> 5)
fn next(n: Int) -> Int = n + 1;
test filled = { fill(9); }
@given(filled)
test twice = { fill(9); assert level == 18; }
@given(twice)
test thrice = { fill(9); assert level == 27; }
test wrong = { fill(9); assert level == 8; }
@given(wrong)
test after_wrong = { drain(); }
test open = { assert ?how; }
test sums(a: 0..=99, b: 0..=99) = { assert a + b == b + a; }
test differs(a: 0..=99, b: 0..=9) = { assert a != 7 or b < 5; }
law fits(t: Trace[fill | drain]) = t.states.all(w => w.level <= 30);
law low(t: Trace[fill | drain]) = t.states.all(w => w.level <= 20);
law counted(t: Trace[fill | drain]) = t.steps.all(s => s.after.calls >= s.before.calls);
law adds(n: 0..=99, m: 0..=99) = n + m >= n;
"#;

fn program() -> Checked {
    let p =
        load_sources(vec![("m".into(), "m.slg".into(), PROGRAM.into())]).unwrap_or_else(|e| panic!("{}", e.render()));
    spec_lang_check::check(p).unwrap_or_else(|e| panic!("{:?}", e.errors))
}

/// All that a report has of a check but its time. What a red one took hangs on the threads.
fn said(c: &CheckResult) -> String {
    let took = (c.status == Status::Pass).then_some(c.took);
    format!(
        "{}: {:?} {} {:?} {:?} {took:?} {:?} {}",
        c.name, c.status, c.evidence, c.diag, c.digest, c.unmet, c.vacuous
    )
}

/// What a run of `chosen` gives, whether it was stopped, and the names in the order in which they were heard.
fn run(
    p: &Checked,
    chosen: &[Check],
    jobs: usize,
    store: &Store,
    stops: &(dyn Fn() -> bool + Sync),
) -> (Vec<String>, bool, Vec<String>) {
    let index = Index::of(&p.prog, &Moves::default());
    let heard = Mutex::new(Vec::new());
    let hears = |c: &CheckResult| heard.lock().unwrap().push(c.name.clone());
    let tested = run_heard(p, &index, chosen, Config { jobs, ..FEW }, store, &hears, stops);
    (tested.report.checks.iter().map(said).collect(), tested.stopped, heard.into_inner().unwrap())
}

#[test]
fn a_check_gives_what_it_gives_alone_on_any_number_of_threads() {
    let p = program();
    let all = checks(&p.prog);
    let mut alone = Runner::new(&p, Config { jobs: 1, ..FEW });
    let alone: Vec<String> = all.iter().map(|c| said(&alone.check(*c).check)).collect();
    let red = alone.iter().filter(|s| !s.contains(": Pass ")).count();
    assert_eq!(red, 5, "{alone:#?}");
    for jobs in [1, 2, 8] {
        let (now, stopped, mut heard) = run(&p, &all, jobs, &Store::Off, &|| false);
        assert_eq!(now, alone, "{jobs} threads");
        assert!(!stopped);
        // The green ones last, in the order of the report.
        let green: Vec<&str> = now.iter().filter_map(|s| s.split_once(": Pass ")).map(|(name, _)| name).collect();
        assert_eq!(heard.split_off(red), green, "{jobs} threads");
    }
}

/// Name and status of each check: what a kept case adds to a red one is said nowhere else.
fn verdicts(all: &[String]) -> Vec<String> {
    let verdict = |c: &String| {
        let (name, rest) = c.split_once(": ")?;
        Some(format!("{name}: {}", rest.split(' ').next()?))
    };
    all.iter().filter_map(verdict).collect()
}

#[test]
fn a_run_that_is_stopped_says_so_and_keeps_only_what_had_ended() {
    let p = program();
    let all = checks(&p.prog);
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("pool-stopped");
    let _ = std::fs::remove_dir_all(&dir);
    let store = Store::On(Cache::at(&dir));
    let whole = verdicts(&run(&p, &all, 2, &Store::Off, &|| false).0);
    for jobs in [1, 2, 8] {
        for after in [0, 1, 5, 20] {
            let asked = AtomicU32::new(0);
            let stops = || asked.fetch_add(1, Ordering::Relaxed) >= after;
            let (some, stopped, heard) = run(&p, &all, jobs, &store, &stops);
            assert_eq!(some.len(), heard.len());
            assert_eq!(stopped, some.len() < all.len());
            let some = verdicts(&some);
            assert!(some.iter().all(|c| whole.contains(c)), "{jobs} threads, stopped after {after}: {some:#?}");
        }
    }
    let (now, stopped, _) = run(&p, &all, 2, &store, &|| false);
    assert!(!stopped);
    assert_eq!(verdicts(&now), whole);
}
