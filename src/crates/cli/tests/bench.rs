//! `spec-lang bench`: a time for each side that answers right, and a word for each that has none.

// What is printed runs on no Windows.
#![cfg(unix)]
#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_wire::Json;
use std::path::{Path, PathBuf};
use std::process::Command;

const COUNTER: &str = "
state n: Int = 0;
rule add(by: 1..=9) = { n = n + by; }
law only_up(t: Trace[add]) = t.steps.all(s => s.before.n < s.after.n);
@cases(1 -> 2)
fn next(i: Int) -> Int = i + 1;
";

fn project(name: &str, source: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("bench-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("m.slg"), source).unwrap();
    dir
}

fn bench(dir: &Path, args: &[&str]) -> (i32, String) {
    let args = [&["bench"], args, &["--times", "1", "--traces", "5"]].concat();
    let out = Command::new(env!("CARGO_BIN_EXE_spec-lang")).args(args).current_dir(dir).output().unwrap();
    (out.status.code().unwrap(), String::from_utf8(out.stdout).unwrap())
}

/// TypeScript stands for the others: it has nothing to compile.
#[test]
fn a_side_that_answers_right_has_a_time() {
    let dir = project("right", COUNTER);
    let (code, table) = bench(&dir, &["--target", "ts"]);
    assert_eq!(code, 0, "{table}");
    let rows: Vec<Vec<&str>> = table.lines().map(|l| l.split_whitespace().collect()).collect();
    assert_eq!((rows[1][0], rows[1][2], rows[2][0], rows[2].len()), ("interpreter", "1", "ts", 4), "{table}");
    assert!(table.contains("2 checks, seed 0, 100 runs of a property, 5 traces of up to 40 steps."), "{table}");

    let (code, reply) = bench(&dir, &["--target", "ts", "--json"]);
    let reply = Json::parse(&reply).unwrap();
    let sides = reply.get("result").and_then(|r| r.get("sides")).and_then(Json::as_arr).unwrap();
    let names: Vec<&str> = sides.iter().filter_map(|s| s.get("side")?.as_str()).collect();
    assert_eq!((code, names), (0, vec!["interpreter", "ts"]));
    assert!(sides.iter().all(|s| s.get("seconds").is_some() && s.get("wrong").is_none()), "{sides:?}");
}

#[test]
fn a_program_that_is_not_green_is_not_compared() {
    let dir = project("red", &COUNTER.replace("1 -> 2", "1 -> 3"));
    let (code, reply) = bench(&dir, &["--target", "ts", "--json"]);
    assert_eq!(code, 1);
    assert!(reply.contains("m.next[0] is fail") || reply.contains("is fail: only of a program"), "{reply}");
}
