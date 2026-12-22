//! What `spec-lang test` can be asked besides whether all is well: some checks, many seeds, another language, again at
//! every change.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_wire::Json;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// A directory of its own, with a program and a cache.
struct Place(PathBuf);

impl Place {
    fn new(name: &str, program: &str) -> Place {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("asked-{name}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("src")).unwrap();
        let place = Place(dir);
        place.write(program);
        place
    }

    fn write(&self, program: &str) {
        // Whole at once, as an editor saves it.
        let beside = self.0.join("new");
        fs::write(&beside, program).unwrap();
        fs::rename(beside, self.0.join("src/main.slg")).unwrap();
    }

    fn test(&self, args: &[&str]) -> Command {
        let mut test = Command::new(env!("CARGO_BIN_EXE_spec-lang"));
        test.arg("test").arg(self.0.join("src")).args(args).env("SPEC_LANG_CACHE", self.0.join("cache"));
        test
    }

    /// The exit code and the reply.
    fn reply(&self, args: &[&str]) -> (Option<i32>, Json) {
        let out = self.test(&[args, &["--json"]].concat()).output().unwrap();
        let text = String::from_utf8(out.stdout).unwrap();
        (out.status.code(), Json::parse(&text).unwrap_or_else(|e| panic!("{e}: {text}")))
    }
}

/// `at(&reply, "result.counts.passed")`.
fn at<'j>(j: &'j Json, path: &str) -> &'j Json {
    path.split('.').fold(j, |j, key| j.get(key).unwrap_or_else(|| panic!("no {key} of {path} in {j}")))
}

fn names(j: &Json) -> Vec<&str> {
    let checks = at(j, "result.checks").as_arr().unwrap();
    checks.iter().map(|c| c.get("check").and_then(Json::as_str).unwrap()).collect()
}

const PROGRAM: &str = "fn one() -> Int = 1;\ntest ones = { assert one() == 1; }\n\
    test rare(n: 0..=9999) = { assert n mod 200 != 7; }\ntest small(n: 0..=9) = { assert n < 10; }\n";

#[test]
fn some_checks() {
    let place = Place::new("some", PROGRAM);
    let (code, one) = place.reply(&["one"]);
    assert_eq!((code, names(&one)), (Some(0), vec!["main.ones"]));
    assert_eq!(at(&one, "result.counts.notChosen").as_int(), Some(2));
    let (code, none) = place.reply(&["nope"]);
    assert_eq!(code, Some(1));
    assert_eq!(at(&none, "result.why").as_str(), Some("`nope` names nothing in this program"));
}

/// Seeds are tried in their order until one shows something, and what it shows is not lost to the next run.
#[test]
fn many_seeds() {
    let place = Place::new("seeds", PROGRAM);
    let alone = |seed: i128| place.reply(&["--no-cache", "--seed", &seed.to_string()]).0;
    let first = (0..200).find(|seed| alone(*seed) == Some(1)).unwrap();
    assert!(first > 0, "the first seed says nothing of the others");
    let range = |last: i128| format!("0..={last}");
    let (code, green) = place.reply(&["--seeds", &range(first - 1)]);
    assert_eq!((code, at(&green, "result.settings.seed").as_int()), (Some(0), Some(first - 1)));
    assert_eq!(names(&green).len(), 3);
    let (code, red) = place.reply(&["--seeds", &range(first + 5)]);
    assert_eq!((code, at(&red, "result.settings.seed").as_int()), (Some(1), Some(first)));
    assert_eq!(at(&red, "result.counts.passed").as_int(), Some(2));
    assert_eq!(place.reply(&[]).0, Some(1), "the plain run tries what was found");
}

#[test]
fn the_same_in_another_language() {
    let place = Place::new(
        "on",
        &format!("{PROGRAM}fn far() -> Int = foreign c \"far\";\ntest there = {{ assert far() == 1; }}\n"),
    );
    let (code, reply) = place.reply(&["--on", "ruby"]);
    let on = at(&reply, "result.on");
    assert_eq!((code, at(on, "same").as_int()), (Some(0), Some(3)), "{on}");
    assert_eq!(at(on, "notTransferable").to_string(), r#"["main.there"]"#);
    assert_eq!(at(on, "diverges").to_string(), "[]");
    // What the target said last is there to be changed: a bug of the backend is red though every check passes here.
    let suite = PathBuf::from(at(on, "dir").as_str().unwrap()).join("bin/test");
    let there = r#"#!/bin/sh
echo '{"check":"main.ones","status":"pass","digest":"0000000000000000"}'"#;
    let real = fs::read_to_string(&suite).unwrap();
    fs::write(&suite, there).unwrap();
    let (code, reply) = place.reply(&["ones", "--on", "ruby"]);
    assert_eq!((code, at(&reply, "result.on.same").as_int()), (Some(0), Some(1)), "a changed file is printed again");
    assert_eq!(fs::read_to_string(&suite).unwrap(), real);
}

#[test]
fn again_at_every_change() {
    let place = Place::new("watch", "test a = { assert 1 == 1; }");
    let mut test = place.test(&["--watch", "--json"]).stdout(Stdio::piped()).spawn().unwrap();
    let mut lines = BufReader::new(test.stdout.take().unwrap()).lines();
    let mut next = || Json::parse(&lines.next().unwrap().unwrap()).unwrap();
    assert_eq!(at(&next(), "ok").as_bool(), Some(true));
    place.write("test a = { assert 1 == 2; }");
    assert_eq!(at(&next(), "ok").as_bool(), Some(false));
    place.write("test a = ");
    assert_eq!(at(&next(), "result.stage").as_str(), Some("parse"));
    place.write("test a = { assert 2 == 2; }");
    assert_eq!(at(&next(), "ok").as_bool(), Some(true));
    test.kill().unwrap();
    test.wait().unwrap();
}

/// Seats that count every member as an owner: too rare a mistake for one seed to be sure of.
#[test]
fn more_seeds_find_what_one_may_miss() {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/p01-seat-limits");
    let place = Place::new("rare", "");
    fs::remove_file(place.0.join("src/main.slg")).unwrap();
    for file in ["seats.slg", "laws.slg"] {
        let text = fs::read_to_string(corpus.join(file)).unwrap();
        let broken = text.replace("k.org == org and seats[k] == Owner", "k.org == org");
        fs::write(place.0.join("src").join(file), broken).unwrap();
    }
    let (code, red) = place.reply(&["always_owned", "--seeds", "0..=19"]);
    assert_eq!((code, at(&red, "result.counts.failed").as_int()), (Some(1), Some(1)));
}

#[test]
fn what_no_check_notices() {
    let program = "state n: Int = 0;
@guard(by > 0 else Nothing)
rule up(by: Int) = { n = n + by; }
fn twice(x: Int) -> Int = x + x;
test ups = { up(2); up(0) -> fail Nothing; }
test never(x: 0..=9) = { if x > 9 { assert x == 0; } assert twice(x) == 2 * x; }
law grows(t: Trace[up]) = t.steps.all(s => s.event.by == 123456 implies s.after.n >= s.before.n);
";
    let place = Place::new("mutants", program);
    let (code, reply) = place.reply(&["--mutate"]);
    let mutants = at(&reply, "result.mutants");
    assert_eq!(code, Some(0), "a question is no failure");
    let unnoticed = |of: &str| -> Vec<String> {
        let list = at(mutants, of).get("unnoticed").and_then(Json::as_arr).unwrap();
        let text = |m: &Json, key: &str| m.get(key).and_then(Json::as_str).unwrap().to_string();
        list.iter()
            .map(|m| format!("{} {}: {} | {}", text(m, "decl"), text(m, "op"), text(m, "was"), text(m, "is")))
            .collect()
    };
    // `ups` never looks at `n`, and calls `up` with 2 and 0, never 1. `twice` is pinned.
    let changes = ["main.up number: 0 | 1", "main.up statement gone: n = n + by; | ", "main.up arithmetic: + | -"];
    assert_eq!(unnoticed("changes"), changes);
    // One stands where no number comes to, the other's premise asks for a number nobody draws.
    let denials = [
        "main.never denial: x == 0 | (not (x == 0))",
        "main.grows denial: s.after.n >= s.before.n | (not (s.after.n >= s.before.n))",
    ];
    assert_eq!(unnoticed("denials"), denials);
}
