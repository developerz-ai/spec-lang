//! `test --json --stream`: each check when it ends, those first that are worth knowing first, then the reply that
//! `--json` alone gives.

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
fn what_was_red_comes_first_then_what_is_new_then_the_rest() {
    let dir = place("order");
    write(&dir, "1", "3");
    let all = ["main.a pass", "main.b fail", "main.c pass", "main.always pass"];
    assert_eq!(streamed(&dir).0, all, "of a program nobody has seen, the law last");
    write(&dir, "1", "1 + 2");
    let (lines, reply) = streamed(&dir);
    assert_eq!(lines, ["main.b fail", "main.c pass", "main.always pass", "main.a pass"]);
    // The report does not hang on what was known.
    let named = |reply: &str| {
        let reply = Json::parse(reply).unwrap();
        let checks = reply.get("result").unwrap().get("checks").unwrap().as_arr().unwrap().to_vec();
        checks.iter().map(|c| c.get("check").unwrap().as_str().unwrap().to_string()).collect::<Vec<_>>()
    };
    assert_eq!(named(&reply), ["main.always", "main.a", "main.b", "main.c"]);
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
