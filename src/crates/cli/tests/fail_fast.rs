//! `test --fail-fast`: one red check with what it shows, and how many were not run.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_wire::Json;
use std::path::Path;
use std::process::Command;

const RED: &str = "fn one() -> Int = 2;\nstate n: Int = 0;\nrule touch() = { n = one(); }\n\
    law always(t: Trace[touch]) = t.states.last.n < 2;\nlaw never(t: Trace[touch]) = t.states.last.n != 2;\n\
    test a = { assert one() == 1; }\ntest b = { assert one() == 1; }\ntest c = { assert one() == 2; }\n";

/// The exit code, and what is said.
fn test(name: &str, program: &str, flags: &[&str]) -> (Option<i32>, String) {
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("fail_fast_{name}.slg"));
    std::fs::write(&file, program).unwrap();
    let mut test = Command::new(env!("CARGO_BIN_EXE_spec-lang"));
    let out = test.arg("test").arg(&file).args(["--no-cache", "--no-mends"]).args(flags).output().unwrap();
    (out.status.code(), String::from_utf8(out.stdout).unwrap() + &String::from_utf8(out.stderr).unwrap())
}

#[test]
fn it_ends_with_one_red_check_and_says_how_many_were_not_run() {
    let (code, whole) = test("text", RED, &[]);
    assert_eq!((code, whole.matches("FAIL").count(), whole.contains("not run")), (Some(1), 4, false), "{whole}");
    let (code, text) = test("text", RED, &["--fail-fast"]);
    assert_eq!((code, text.matches("FAIL").count()), (Some(1), 1), "{text}");
    assert!(text.contains("4 checks were not run, and nothing is known of what they say"), "{text}");
    assert!(!text.contains("not asked for"), "{text}");
    let (code, reply) = test("text", RED, &["--fail-fast", "--json"]);
    let reply = Json::parse(&reply).unwrap();
    let count = |of: &str| reply.get("result").unwrap().get("counts").unwrap().get(of).and_then(Json::as_int);
    assert_eq!((code, count("failed"), count("passed")), (Some(1), Some(1), Some(0)));
    assert_eq!((count("notRun"), count("notChosen")), (Some(4), None));
}

#[test]
fn a_green_program_is_run_as_a_whole() {
    let green = "fn one() -> Int = 1;\ntest a = { assert one() == 1; }\ntest b = { assert one() < 2; }\n";
    let (code, text) = test("green", green, &["--fail-fast"]);
    assert_eq!((code, text.contains("2 checks: 2 passed"), text.contains("not run")), (Some(0), true, false), "{text}");
}

#[test]
fn what_needs_every_check_does_not_take_it() {
    for (flag, value) in [("--coverage", None), ("--on", Some("ts"))] {
        let flags: Vec<&str> = ["--fail-fast", flag].into_iter().chain(value).collect();
        let (code, text) = test("refused", RED, &flags);
        assert_eq!((code, text.contains(&format!("--fail-fast takes no {flag}"))), (Some(2), true), "{text}");
    }
}
