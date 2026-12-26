//! All checks on one pool of threads ([`Runner::many`]) against one after another ([`run_all`]): each is told once, and is
//! judged the same.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_ir::load_sources;
use spec_lang_testing::{CheckResult, Config, Heard, Runner, Status, Stops, checks, run_all};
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
    kept: 256 << 20,
    digests: true,
};

/// Green and red of every kind: rows, tests that start from the end of another, one that a hole blocks, properties and
/// laws that hold, that break early and late, and one that has no run, for its start cannot be built. Two start from the
/// end of a test, and one mentions a constant that its runs never read: each thread needs these for itself.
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
@given(filled)
test from_there(n: 1..=9) = { fill(n); assert level == 9 + n; }
@given(filled)
law stays(t: Trace[fill | drain]) = t.states.all(w => w.level <= 30);
const far: Int = (1..=50).sum();
test near(n: 0..=9) = { assert n < 10 or n == far; }
law adds(n: 0..=99, m: 0..=99) = n + m >= n;
law grows(n: 0..=99) = n + 1 > n;
";

fn program() -> Checked {
    checked(PROGRAM)
}

fn checked(text: &str) -> Checked {
    let loaded = load_sources(vec![("m".into(), "m.slg".into(), text.into())]);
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
    runner.many(&checks(&p.prog), stops, &mut |at, heard| match heard {
        Heard::Broke(broke) => panic!("no run here takes long: {broke:?}"),
        Heard::Ended(judged) => told.push((at, said(&judged.check))),
    });
    told.sort();
    told
}

#[test]
fn each_check_is_told_once_and_judged_as_when_it_runs_alone() {
    let p = program();
    let alone = alone(&p);
    let green = alone.iter().filter(|(_, c)| c.contains(": Pass ")).count();
    assert_eq!((alone.len(), green), (19, 10), "{alone:#?}");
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

/// Red: two of which a run takes long, and one of which it does not. One stops at a hole, which is not red.
const SLOW: &str = "
state level: Int = 0;
rule fill(by: 1..=9) = { level = level + by; }
fn slowly(n: Int) -> Int = {
  var at = 0;
  for _ in 1..=6_000 { at = n; }
  return at;
}
law low(t: Trace[fill]) = slowly(t.states.last.level) <= 20;
law quick(t: Trace[fill]) = t.states.last.level <= 20;
law open(t: Trace[fill]) = slowly(t.states.last.level) <= ?most;
law same(t: Trace[fill]) = slowly(t.states.last.level) == t.states.last.level;
test small(n: 0..=99) = { assert slowly(n) < 9; }
";

#[test]
fn what_takes_long_to_make_small_is_said_to_be_red_before_and_its_end_comes_next() {
    let p = checked(SLOW);
    let all = checks(&p.prog);
    for jobs in [1, 2, 8] {
        let mut told: Vec<(String, String)> = Vec::new();
        let mut before = Vec::new();
        Runner::new(&p, Config { jobs, ..FEW }).many(&all, &|| false, &mut |at, heard| {
            let name = all[at].name(&p.prog);
            let says = match heard {
                Heard::Broke(broke) => {
                    before.push((name.clone(), broke));
                    "red".to_string()
                }
                Heard::Ended(judged) => {
                    let notes = judged.check.diag.map(|d| d.notes.join("; ")).unwrap_or_default();
                    // The run that was named is the one the report names.
                    if let Some((_, broke)) = before.iter().find(|(of, _)| *of == name) {
                        assert!(notes.contains(&broke.on), "{} is not in {notes}", broke.on);
                    }
                    format!("{:?}", judged.check.status)
                }
            };
            told.push((name, says));
        });
        for name in ["m.low", "m.small"] {
            let at = told.iter().position(|(of, says)| of == name && says == "red");
            let at = at.unwrap_or_else(|| panic!("nobody heard of {name} before: {told:#?}"));
            assert_eq!(told[at + 1], (name.into(), "Fail".into()), "{jobs} threads");
        }
        assert_eq!((told.len(), before.len()), (all.len() + 2, 2), "{jobs} threads: {told:#?}");
        let calls = |name: &str| before.iter().find(|(of, _)| of == name).unwrap().1.calls;
        assert!(calls("m.low").is_some_and(|n| n > 1), "as it was found: {:?}", calls("m.low"));
        assert_eq!(calls("m.small"), None);
    }
}
