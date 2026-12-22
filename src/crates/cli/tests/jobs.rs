//! Threads change how long a run takes, never what it prints: the same seed
//! gives the same report, counterexamples included, with 1 or 16 workers.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;
use std::process::Command;

/// The report on a program of the repository, without the run's time on its last line.
fn report(program: &str, jobs: &str) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_spec-lang"))
        .arg("test")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..").join(program))
        .args(["--no-cache", "--jobs", jobs])
        .output()
        .unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    let (report, _time) = text.rsplit_once(" blocked in ").unwrap_or_else(|| panic!("no report: {text}"));
    report.to_string()
}

#[test]
fn a_green_program_reports_the_same_on_any_number_of_workers() {
    assert_eq!(report("pocs/todo-app/src", "1"), report("pocs/todo-app/src", "16"));
}

#[test]
fn a_counterexample_is_the_same_on_any_number_of_workers() {
    for (program, code) in [("src/golden/F-LAW/missing-state-law", "F-LAW"), ("src/golden/F-TEST/property", "F-TEST")] {
        let one = report(program, "1");
        assert!(one.contains(code) && one.contains("counterexample"), "{one}");
        assert_eq!(one, report(program, "16"));
    }
}
