//! `test --json --stream`: a red check when it is known, those near to what was changed before the others, then the green
//! ones, then the reply that `--json` alone gives.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_wire::Json;
use std::path::{Path, PathBuf};
use std::process::Command;

/// A folder of its own, with a cache in it.
fn place(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("stream").join(name);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).unwrap();
    }
    std::fs::create_dir_all(dir.join("program")).unwrap();
    dir
}

fn test(dir: &Path, flags: &[&str]) -> String {
    let mut test = Command::new(env!("CARGO_BIN_EXE_spec-lang"));
    let out = test.arg("test").arg(dir.join("program")).args(flags).env("SPEC_LANG_CACHE", dir.join("cache")).output();
    String::from_utf8(out.unwrap().stdout).unwrap()
}

fn write(dir: &Path, first: &str, third: &str) {
    let text = format!(
        "fn one() -> Int = {first};\nfn two() -> Int = 2;\nfn three() -> Int = {third};\n\
         law always(t: Trace[touch]) = one() == 1;\nstate n: Int = 0;\nrule touch() = {{ n = 1; }}\n\
         test a = {{ assert one() == 1; }}\ntest b = {{ assert two() == 3; }}\ntest c = {{ assert three() == 3; }}\n"
    );
    std::fs::write(dir.join("program/main.slg"), text).unwrap();
}

/// The lines before the reply as `name status`, and the reply.
fn streamed(dir: &Path) -> (Vec<String>, String) {
    let out = test(dir, &["--json", "--stream"]);
    let mut lines: Vec<&str> = out.lines().collect();
    let reply = lines.pop().unwrap().to_string();
    let say = |line: &&str| {
        let check = Json::parse(line).unwrap_or_else(|e| panic!("{line}: {e:?}"));
        let of = |key: &str| check.get(key).and_then(Json::as_str).unwrap().to_string();
        assert_eq!(of("event"), "check", "{line}");
        assert_eq!(check.get("diagnostic").is_some(), of("status") != "pass", "{line}");
        format!("{} {}", of("check"), of("status"))
    };
    (lines.iter().map(say).collect(), reply)
}

#[test]
fn what_is_red_comes_first_then_what_is_green_as_the_report_has_it() {
    let dir = place("order");
    write(&dir, "1", "3");
    let all = ["main.b fail", "main.always pass", "main.a pass", "main.c pass"];
    assert_eq!(streamed(&dir).0, all, "of a program nobody has seen");
    write(&dir, "1", "1 + 2");
    let (lines, reply) = streamed(&dir);
    assert_eq!(lines, all, "of one that was red before");
    // The report does not hang on what was known.
    let named = |reply: &str| {
        let reply = Json::parse(reply).unwrap();
        let checks = reply.get("result").unwrap().get("checks").unwrap().as_arr().unwrap().to_vec();
        checks.iter().map(|c| c.get("check").unwrap().as_str().unwrap().to_string()).collect::<Vec<_>>()
    };
    assert_eq!(named(&reply), ["main.always", "main.a", "main.b", "main.c"]);
}

#[test]
fn of_two_that_a_change_breaks_the_nearer_comes_first() {
    let dir = place("near");
    let write = |one: &str| {
        let text = format!(
            "fn one() -> Int = {one};\nfn over() -> Int = one();\n\
             test far = {{ assert over() == 1; }}\ntest near = {{ assert one() == 1; }}\n"
        );
        std::fs::write(dir.join("program/main.slg"), text).unwrap();
    };
    let lines = || -> Vec<String> {
        let out = test(&dir, &["--json", "--stream", "--jobs", "1"]);
        let checks = out.lines().map(|line| Json::parse(line).unwrap());
        checks.filter_map(|c| Some(c.get("check")?.as_str()?.to_string())).collect()
    };
    write("1");
    assert_eq!(lines(), ["main.far", "main.near"], "as the report has them");
    write("2");
    assert_eq!(lines(), ["main.near", "main.far"], "one name leads to `one` from the first, two from the second");
}

#[test]
fn the_reply_is_the_one_without_a_stream() {
    let dir = place("reply");
    write(&dir, "1", "3");
    test(&dir, &["--json"]);
    let alone = test(&dir, &["--json"]);
    assert_eq!(streamed(&dir).1, alone.trim_end());
}

#[test]
fn as_text_what_mends_a_check_stands_after_the_checks() {
    let dir = place("text");
    write(&dir, "1", "3");
    let text = test(&dir, &[]);
    let at = |part: &str| text.find(part).unwrap_or_else(|| panic!("no {part:?} in\n{text}"));
    let order =
        ["FAIL    test     b", "F-TEST", "pass    test     c", "mends\n", "main.b\n", "fix: ", "test    failure"];
    let places: Vec<usize> = order.iter().map(|part| at(part)).collect();
    assert!(places.is_sorted(), "{places:?} in\n{text}");
}

/// A law whose runs take long: that it is red is said before what broke it is made small, in a line that is no verdict.
#[test]
fn what_takes_long_to_make_small_is_said_to_be_red_before() {
    let dir = place("before");
    let text = "state total: Int = 0;\nrule add(k: 1..=9) = { total = total + k; }\n\
        fn slowly(n: Int) -> Int = {\n  var at = 0;\n  for _ in 1..=6_000 { at = n; }\n  return at;\n}\n\
        law low(t: Trace[add]) = slowly(t.states.last.total) <= 20;\n";
    std::fs::write(dir.join("program/main.slg"), text).unwrap();
    let few = ["--traces", "20", "--no-cache", "--no-mends"];
    let ask = |flags: &[&str]| test(&dir, &[&few, flags].concat());
    let (stream, alone) = (ask(&["--json", "--stream"]), ask(&["--json"]));
    let lines: Vec<Json> = stream.lines().map(|line| Json::parse(line).unwrap()).collect();
    let [red, ended, _] = lines.as_slice() else { panic!("{stream}") };
    let of = |line: &Json, key: &str| line.get(key).and_then(Json::as_str).unwrap_or_default().to_string();
    assert_eq!(["event", "check", "kind"].map(|key| of(red, key)), ["red", "main.low", "law"]);
    assert_eq!(["event", "check", "status"].map(|key| of(ended, key)), ["check", "main.low", "fail"]);
    let (on, calls) = (of(red, "on"), red.get("calls").and_then(Json::as_int).unwrap());
    assert!(on.starts_with("trace ") && on.contains(", seed ") && calls > 1, "{stream}");
    assert!(!alone.contains("\"event\"") && alone.contains(&on), "{alone}");
    let text = ask(&[]);
    let said =
        format!("  red: main.low on {on}, {calls} calls. A smaller case is looked for, and the report of the check");
    let (at, verdict) = (text.find(&said), text.find("FAIL"));
    assert!(at.is_some() && at < verdict, "{said:?} is not first in\n{text}");
    assert_eq!(text.matches("FAIL").count(), 1, "{text}");
}
