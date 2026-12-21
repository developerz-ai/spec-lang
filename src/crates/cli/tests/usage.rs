//! A wrong command line ends with exit code 2 and says why; a red program ends
//! with 1. The verdicts on programs are pinned by `golden.rs`.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use std::process::Command;

/// Exit code, standard output and standard error of `spec-lang <args>`.
fn run(args: &[&str]) -> (Option<i32>, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_spec-lang")).args(args).output().unwrap();
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    (out.status.code(), text(&out.stdout), text(&out.stderr))
}

#[test]
fn a_wrong_command_line_ends_with_2_and_says_why() {
    let wrong: [(&[&str], &str); 8] = [
        (&[], "usage: spec-lang <command>"),
        (&["no-such-command"], "usage: spec-lang <command>"),
        (&["test"], "missing <project>"),
        (&["test", "a", "b"], "unexpected argument \"b\""),
        (&["test", "a", "--fast"], "unknown flag --fast"),
        (&["test", "a", "--seed"], "--seed needs a value"),
        (&["test", "a", "--runs", "many"], "--runs: not a number: many"),
        (&["test", "a", "--deny", "errors"], "--deny takes `warnings`"),
    ];
    for (args, why) in wrong {
        let (code, out, err) = run(args);
        assert_eq!((code, out.as_str()), (Some(2), ""), "{args:?}");
        assert!(err.contains(why), "{args:?}: {err}");
    }
}

#[test]
fn a_program_that_is_not_there_is_an_error_of_the_parse_stage() {
    let (code, out, err) = run(&["test", "no/such/program"]);
    assert_eq!((code, err.as_str()), (Some(1), ""));
    assert!(out.contains("error[E-LOAD]: no/such/program: no such file or directory"), "{out}");
}

#[test]
fn help_is_not_an_error() {
    let (code, out, _) = run(&["--help"]);
    assert_eq!(code, Some(0));
    assert!(out.starts_with("usage: spec-lang <command>"), "{out}");
}
