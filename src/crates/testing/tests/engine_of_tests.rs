//! The test engine finds, shrinks and reports.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_ir::load_sources;
use spec_lang_testing::{Config, Kind, Status, run_all};
use spec_lang_types::Checked;

fn program(src: &str) -> Checked {
    match load_sources(vec![("m".into(), "m.slg".into(), src.to_string())]) {
        Ok(p) => Checked::typed(p).unwrap(),
        Err(f) => panic!("{}", f.render()),
    }
}

fn small() -> Config {
    Config { traces: 50, steps: 10, runs: 50, ..Config::default() }
}

#[test]
fn a_false_law_gives_a_short_counterexample_as_a_test() {
    let p = program(
        "state n: Int = 0;\nrule up(k: Int) = { n = n + k; }\n\
         law stays_small(t: Trace[up]) = t.states.all(w => w.n < 5);",
    );
    let r = run_all(&p, small());
    let law = r.checks.iter().find(|c| c.kind == Kind::Law).unwrap();
    assert_eq!(law.status, Status::Fail);
    let d = law.diag.as_ref().unwrap();
    assert_eq!(d.code, "F-LAW");
    let shortest = "test stays_small_counterexample = {\n  up(5);\n  // the trace starts here\n  assert n < 5;\n}";
    assert_eq!(d.counterexample.as_ref().unwrap().test.as_deref(), Some(shortest));
    assert!(d.notes.iter().any(|n| n.starts_with("trace 0 of 50, seed ")), "{:?}", d.notes);
}

/// Of `p implies q` the test asks `q` alone only where `p` is known to hold, and an address is no comment.
#[test]
fn a_premise_in_which_a_law_stops_stays_in_the_test() {
    let p = program(
        "state n: Int = 0;\nrule up(k: Int) = { n = n + 1; }\n@pre(k < 1)\nfn low(k: Int) -> Bool = true;\n\
         law far(t: Trace[up], u: Url) = t.states.all(w => low(w.n) and url\"http://a.b/\" != u implies w.n > -1);\n\
         law near(t: Trace[up]) = t.steps.all(s => low(s.after.n) and s.reply.is(Ok(_)) implies true);\n\
         law held(t: Trace[up]) = t.steps.all(s => s.reply.is(Ok(_)) implies s.after.n < 1);",
    );
    let r = run_all(&p, small());
    let test = |name: &str| {
        let law = r.checks.iter().find(|c| c.name.ends_with(name)).unwrap();
        law.diag.as_ref().unwrap().counterexample.as_ref().unwrap().test.clone()
    };
    let far = test("far").unwrap();
    assert!(far.contains("assert low(n) and url\"http://a.b/\" != u implies n > -1;"), "{far}");
    assert_eq!(test("near"), None);
    assert!(test("held").is_some_and(|test| test.contains("assert n < 1;")), "{:?}", test("held"));
}

#[test]
fn a_property_failure_is_shrunk() {
    let p = program("test small(n: Int) = { assert n < 7; }");
    let r = run_all(&p, small());
    let d = r.checks[0].diag.as_ref().unwrap();
    assert!(d.notes.iter().any(|n| n.contains("small(n: 7)")), "{:?}", d.notes);
}

/// What plays no part is `false`, what does stays as it broke the law.
#[test]
fn a_flag_that_plays_no_part_is_false_in_a_counterexample() {
    let p = program(
        "state n: Int = 0;\nrule add(loud: Bool, twice: Bool) = { n = if twice then n + 2 else n + 1; }\n\
         law one_at_a_time(t: Trace[add]) = t.steps.all(s => s.after.n == s.before.n + 1);",
    );
    let r = run_all(&p, small());
    let d = r.checks[0].diag.as_ref().unwrap();
    let test = d.counterexample.as_ref().unwrap().test.as_ref().unwrap();
    assert!(test.contains("add(false, twice: true);"), "{test}");
}

#[test]
fn a_child_of_a_failing_test_is_blocked_and_runs_are_deterministic() {
    let p = program(
        "state n: Int = 0;\nrule up() -> Int = { n = n + 1; return n; }\ntest a = { up() -> 2; assert n == 2; }\n@given(a)\ntest b = { up(); }",
    );
    let r = run_all(&p, small());
    let status: Vec<Status> = r.checks.iter().map(|c| c.status).collect();
    assert_eq!(status, [Status::Fail, Status::Blocked]);
    let again = run_all(&p, small());
    assert_eq!(format!("{:?}", again.checks[0].diag), format!("{:?}", r.checks[0].diag));
}
