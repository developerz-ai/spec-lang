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
],
"checks":[
"m.add case[0]",
"m.counts case[0]",
"m.counts case[1]",
"m.grows"
]}
"#;
/// The rows of a `fn`, and of a test.
const ADD: &str = r#"{"check":"m.add case[0]","status":"pass","digest":"0"}"#;
const FIRST: &str = r#"{"check":"m.counts case[0]","status":"pass","digest":"1"}"#;
const COUNTS: &str = r#"{"check":"m.counts case[1]","status":"pass","digest":"1"}"#;
/// As Ruby writes it.
const GROWS: &str = r#"{"check": "m.grows", "status": "pass", "digest": "2"}"#;

/// The exit code and all that is said when `bin/test` gives these lines and ends with `code`.
fn asked(test: &str, lines: &[&str], code: i32) -> (Option<i32>, String) {
    asked_with(test, Some(PROVENANCE), lines, code)
}

/// The same in a project with this `provenance.json`, or with none.
fn asked_with(test: &str, provenance: Option<&str>, lines: &[&str], code: i32) -> (Option<i32>, String) {
    asked_after("", test, provenance, lines, code)
}

/// The same in a shell that has run `first`.
fn asked_after(first: &str, test: &str, provenance: Option<&str>, lines: &[&str], code: i32) -> (Option<i32>, String) {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("gate").join(test);
    fs::create_dir_all(dir.join("bin")).expect("a directory");
    let list = dir.join("provenance.json");
    match provenance {
        Some(text) => fs::write(list, text).expect("provenance.json"),
        None if list.exists() => fs::remove_file(list).expect("provenance.json is gone"),
        None => {}
    }
    let said = lines.iter().map(|l| format!("echo '{l}'\n")).collect::<String>();
    fs::write(dir.join("bin/test"), format!("#!/usr/bin/env bash\n{said}exit {code}\n")).expect("bin/test");
    fs::set_permissions(dir.join("bin/test"), fs::Permissions::from_mode(0o755)).expect("it can be run");
    let script = format!("{first}\nset -euo pipefail\n{}", gate::CHECKS);
    let out = Command::new("bash").args(["-c", &script]).current_dir(&dir).output().expect("bash");
    (out.status.code(), String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).into_owned())
}

#[test]
fn checks_that_all_pass_are_counted_and_not_shown() {
    assert_eq!(asked("green", &[ADD, FIRST, COUNTS, GROWS], 0), (Some(0), "4 checks pass\n".to_string()));
}

#[test]
fn one_that_does_not_pass_is_shown() {
    let fails = r#"{"check":"m.grows","status":"fail","why":"m.grows: 2 < 1"}"#;
    let said = format!("{fails}\nbin/test ends with 1\nthe program's checks did not all pass\n");
    assert_eq!(asked("fails", &[ADD, FIRST, COUNTS, fails], 1), (Some(1), said));
}

/// As TypeScript and Rust write it, and as Ruby and C++ do.
#[test]
fn one_that_fails_is_red_whatever_the_runner_ends_with() {
    for (test, sep) in [("ends_well", ""), ("ends_well_spaced", " ")] {
        let fails = format!(r#"{{"check":{sep}"m.grows",{sep}"status":{sep}"fail",{sep}"why":{sep}"m.grows: 2 < 1"}}"#);
        let said = format!("{fails}\nthe program's checks did not all pass\n");
        assert_eq!(asked(test, &[ADD, FIRST, COUNTS, &fails], 0), (Some(1), said));
    }
}

/// Nobody knows what the checks said where that cannot be written down, in a project without checks too.
#[test]
fn what_nobody_could_write_down_is_red() {
    let none = "{\"spans\":[\n],\n\"checks\":[\n]}\n";
    assert_eq!(asked_with("no_checks", Some(none), &[], 0), (Some(0), "0 checks pass\n".to_string()));
    // As on a disk that is full: no file takes a byte.
    let full = "trap '' XFSZ\nulimit -f 0";
    for (lines, code, says) in [
        (&[][..], 1, "bin/test ends with 1\nthe program's checks did not all pass\n"),
        (&[ADD][..], 0, "what the checks said could not be written down\n"),
    ] {
        let (ended, said) = asked_after(full, "full", Some(none), lines, code);
        assert_eq!(ended, Some(1), "{said}");
        assert!(said.ends_with(says), "{said}");
    }
}

/// The name of a file is one word of the printed script, and none of it is run.
#[test]
fn a_path_is_one_word_of_the_shell() {
    for (path, word) in [
        ("test/libs/cli/store_test.rb", "test/libs/cli/store_test.rb"),
        ("test/with space_test.rb", "'test/with space_test.rb'"),
        ("test/$(echo no);`echo no`&*_test.rb", "'test/$(echo no);`echo no`&*_test.rb'"),
        ("test/it's_test.rb", r"'test/it'\''s_test.rb'"),
        ("test/\"~#\\_test.rb", "'test/\"~#\\_test.rb'"),
    ] {
        assert_eq!(gate::word(path), word);
        let script = format!("for file in {} end; do printf '%s|' \"$file\"; done", gate::word(path));
        let out = Command::new("bash").args(["-c", &script]).output().expect("bash");
        assert_eq!(String::from_utf8_lossy(&out.stdout), format!("{path}|end|"));
    }
}

#[test]
fn one_that_reaches_a_foreign_body_is_shown_and_no_failure() {
    let blocked = r#"{"check":"m.grows","status":"blocked","why":"foreign"}"#;
    assert_eq!(asked("blocked", &[ADD, FIRST, COUNTS, blocked], 0), (Some(0), format!("{blocked}\n3 checks pass\n")));
}

#[test]
fn one_that_was_printed_and_is_not_asked_is_named() {
    let missing = "printed, and not asked any more: ";
    let end = "the program's checks did not all pass\n";
    assert_eq!(asked("one", &[ADD, FIRST, COUNTS], 0), (Some(1), format!("{missing}m.grows\n{end}")));
    let rows = format!("{missing}m.add case[0]\n{missing}m.counts case[1]\n");
    assert_eq!(
        asked("rows", &[FIRST, GROWS], 0),
        (Some(1), format!("{rows}{end}")),
        "one row of two, and those of a `fn`"
    );
    let all =
        format!("{missing}m.add case[0]\n{missing}m.counts case[0]\n{missing}m.counts case[1]\n{missing}m.grows\n");
    assert_eq!(asked("none", &[], 0), (Some(1), format!("{all}{end}")));
}

#[test]
fn without_the_list_of_what_was_printed_nothing_passes() {
    for (test, provenance) in [("no_file", None), ("empty", Some("")), ("no_list", Some("{\"spans\":[\n]}\n"))] {
        let (code, said) = asked_with(test, provenance, &[ADD, FIRST, COUNTS, GROWS], 0);
        assert_eq!(code, Some(1), "{test}: {said}");
        assert!(
            said.ends_with("provenance.json does not say which checks were printed: build again\n"),
            "{test}: {said}"
        );
    }
}
