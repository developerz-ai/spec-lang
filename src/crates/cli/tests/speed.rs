//! What an answer may cost, in processor time: whoever works with the tool waits for it at every step.
//!
//! The budgets are for this build of the tests, two to three times what it was measured to take, so that a busy machine
//! does not turn them red and a cost that has crept back does.

#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

/// So many runs are timed together: the clock of a process counts hundredths of a second.
const RUNS: u32 = 10;

/// The processor time of the children of this process that ended. Each test is a process of its own.
fn children() -> Duration {
    let stat = std::fs::read_to_string("/proc/self/stat").unwrap();
    // The name of the program, in brackets, may have spaces in it.
    let fields: Vec<&str> = stat.rsplit_once(')').unwrap().1.split_whitespace().collect();
    let ticks: u64 = fields[13..15].iter().map(|n| n.parse::<u64>().unwrap()).sum();
    Duration::from_millis(ticks * 10)
}

fn answer(program: &Path, cache: &Path) {
    let mut test = Command::new(env!("CARGO_BIN_EXE_spec-lang"));
    // How much is sampled is no part of what an unchanged program costs.
    test.args(["test", "--json", "--runs", "5", "--traces", "5"])
        .arg(program)
        .env("SPEC_LANG_CACHE", cache)
        .stdout(Stdio::null());
    assert!(test.status().unwrap().success(), "{}", program.display());
}

/// What one answer about an unchanged program takes.
fn again(program: &str) -> Duration {
    let program = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..").join(program);
    let cache: PathBuf = Path::new(env!("CARGO_TARGET_TMPDIR")).join("speed");
    answer(&program, &cache);
    let before = children();
    (0..RUNS).for_each(|_| answer(&program, &cache));
    (children() - before) / RUNS
}

#[test]
fn an_unchanged_program_is_answered_at_once() {
    for (program, budget) in [("pocs/todo-app/src", 50), ("pocs/platformer/src", 200), ("pocs/chess/src", 300)] {
        let took = again(program);
        assert!(took <= Duration::from_millis(budget), "{program}: {took:?}, and {budget} ms are allowed");
    }
}
