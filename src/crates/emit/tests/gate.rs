//! What each printed `bin/check` asks, as the shell runs it: in a project that has nothing but answers.

#![cfg(unix)]
#![allow(clippy::expect_used)]

use spec_lang_emit::gate;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;

const PROVENANCE: &str = r#"{"spans":[
{"file":"m","start":1,"end":2,"level":"decl","kind":"rule","decl":"m.add","origin":"m.slg:1"},
{"file":"m","start":3,"end":4,"level":"decl","kind":"test","decl":"m.counts","origin":"m.slg:2"},
{"file":"m","start":5,"end":6,"level":"decl","kind":"law","decl":"m.grows","origin":"m.slg:3"}
]}
"#;
const COUNTS: &str = r#"{"check":"m.counts case[1]","status":"pass","digest":"1"}"#;
/// As Ruby writes it.
const GROWS: &str = r#"{"check": "m.grows", "status": "pass", "digest": "2"}"#;

/// The exit code and all that is said when `bin/test` gives these lines and ends with `code`.
fn asked(test: &str, lines: &[&str], code: i32) -> (Option<i32>, String) {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("gate").join(test);
    fs::create_dir_all(dir.join("bin")).expect("a directory");
    fs::write(dir.join("provenance.json"), PROVENANCE).expect("provenance.json");
    let said = lines.iter().map(|l| format!("echo '{l}'\n")).collect::<String>();
    fs::write(dir.join("bin/test"), format!("#!/usr/bin/env bash\n{said}exit {code}\n")).expect("bin/test");
    fs::set_permissions(dir.join("bin/test"), fs::Permissions::from_mode(0o755)).expect("it can be run");
    let script = format!("set -euo pipefail\n{}", gate::CHECKS);
    let out = Command::new("bash").args(["-c", &script]).current_dir(&dir).output().expect("bash");
    (out.status.code(), String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).into_owned())
}

#[test]
fn checks_that_all_pass_are_counted_and_not_shown() {
    assert_eq!(asked("green", &[COUNTS, GROWS], 0), (Some(0), "2 checks pass\n".to_string()));
}

#[test]
fn one_that_does_not_pass_is_shown() {
    let fails = r#"{"check":"m.grows","status":"fail","why":"m.grows: 2 < 1"}"#;
    let said = format!("{fails}\nbin/test ends with 1\nthe program's checks did not all pass\n");
    assert_eq!(asked("fails", &[COUNTS, fails], 1), (Some(1), said));
}

#[test]
fn one_that_reaches_a_foreign_body_is_shown_and_no_failure() {
    let blocked = r#"{"check":"m.grows","status":"blocked","why":"foreign"}"#;
    assert_eq!(asked("blocked", &[COUNTS, blocked], 0), (Some(0), format!("{blocked}\n1 checks pass\n")));
}

#[test]
fn one_that_was_printed_and_is_not_asked_is_named() {
    let missing = "printed, and not asked any more: ";
    let end = "the program's checks did not all pass\n";
    assert_eq!(asked("one", &[COUNTS], 0), (Some(1), format!("{missing}m.grows\n{end}")));
    assert_eq!(asked("none", &[], 0), (Some(1), format!("{missing}m.counts\n{missing}m.grows\n{end}")));
}
