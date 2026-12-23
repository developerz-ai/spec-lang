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
    test rare(n: 0..=9999) = { assert n * n mod 499 != 5; }\ntest small(n: 0..=9) = { assert n < 10; }\n";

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

/// Whether only an example needs a branch is known when every check that comes to it was asked.
#[test]
fn a_branch_for_an_example_among_some_checks() {
    let double = "@cases(4 -> 8, 7 -> 15)\npub fn double(n: Int) -> Int = if n == 7 then 15 else n + n;\n";
    let place = Place::new("special", &format!("{double}test one = {{ assert 1 == 1; }}\n"));
    let codes = |reply: &Json| -> Vec<String> {
        let found = reply.get("diagnostics").and_then(Json::as_arr).unwrap_or_default();
        found.iter().map(|d| at(d, "code").as_str().unwrap().to_string()).collect()
    };
    assert_eq!(codes(&place.reply(&[]).1), ["E-SPECIAL"]);
    assert_eq!(codes(&place.reply(&["double"]).1), ["E-SPECIAL"]);
    assert_eq!(codes(&place.reply(&["double case[2]"]).1), [""; 0], "the other row was not asked");
    assert_eq!(codes(&place.reply(&["one"]).1), [""; 0], "it does not come there");
    // A rule beside the traced one leads to the worlds that a law starts from.
    place.write(
        "state k: Int = 0;\nrule up() = { k = k + 1; }\nrule put(n: 0..=9) = { k = if n == 7 then 0 else n; }\n\
         test puts = { put(7); assert k == 0; }\nlaw small(t: Trace[up]) = t.steps.all(s => s.after.k > s.before.k);\n",
    );
    assert_eq!(codes(&place.reply(&["puts"]).1), [""; 0], "the law was not asked");
}

#[test]
fn a_red_check_without_what_mends_it() {
    let place =
        Place::new("mends", "fn low(n: Int) -> Bool = n <= 3;\ntest t = { assert not low(3); assert low(2); }\n");
    let fixes = |args: &[&str]| {
        let (code, reply) = place.reply(args);
        assert_eq!(code, Some(1));
        let [d] = at(&reply, "diagnostics").as_arr().unwrap() else { panic!("{reply:?}") };
        d.get("fixes").and_then(Json::as_arr).map_or(0, <[Json]>::len)
    };
    assert!(fixes(&[]) > 0);
    assert_eq!(fixes(&["--no-mends"]), 0);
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

/// For whoever looks on: what is not green, and how many are.
#[test]
fn a_watch_leaves_out_what_passes() {
    let place = Place::new("watch-text", "test a = { assert 1 == 2; }\ntest b = { assert 1 == 1; }");
    let mut test = place.test(&["--watch"]).stdout(Stdio::piped()).spawn().unwrap();
    let mut lines = BufReader::new(test.stdout.take().unwrap()).lines().map(Result::unwrap);
    let mut round = || {
        let mut said = String::new();
        while !said.contains("blocked in") {
            said += &(lines.next().unwrap() + "\n");
        }
        said
    };
    let first = round();
    assert!(first.starts_with("  main\n    FAIL    test     a"), "{first}");
    assert!(!first.contains("pass  ") && first.contains("2 checks: 1 passed, 1 failed"), "{first}");
    place.write("test a = { assert 2 == 2; }\ntest b = { assert 1 == 1; }");
    let second = round();
    assert!(!second.contains("FAIL") && second.contains("2 checks: 2 passed"), "{second}");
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
law grows(t: Trace[up]) = t.steps.all(s => (s.event.by mod 1000003) * (s.event.by mod 1000003) mod 1000003 == 239914 implies s.after.n >= s.before.n);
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

/// A mistake can make a loop without an end. Whether a check would notice it, nobody can wait to see.
#[test]
fn a_mutant_without_an_end() {
    let program = "fn count(n: Int) -> Int = { var i = 0; while i < n { i = i + 1; } return i; }
test five = { assert count(5) == 5; }
";
    let (_, reply) = Place::new("endless", program).reply(&["--mutate"]);
    let changes = at(&reply, "result.mutants.changes");
    assert_eq!(at(changes, "undecided").to_string(), r#"{"main.five":2}"#, "`i - 1`, and no statement: {changes}");
}

/// What a mutant may take hangs on what the checks take without it, also when their passes are known.
#[test]
fn mutants_a_second_time() {
    let program = "@cases(4000 -> 7998000)
fn below(n: Int) -> Int = { var sum = 0; for i in 0..<n { sum = sum + i; } return sum; }
@given(tenth)
test sums = { assert below(3000) == 4498500; }
test tenth = { assert below(10) == 45; }
";
    let place = Place::new("mutants-again", program);
    let [first, again, fresh] = [&["--mutate"][..], &["--mutate"], &["--mutate", "--no-cache"]]
        .map(|args| at(&place.reply(args).1, "result.mutants").to_string());
    assert!(first.contains(r#""undecided":{}"#), "{first}");
    assert_eq!((&again, &fresh), (&first, &first));
}

const TANK: &str = "state level: Int = 0;
@guard(level + by <= 30 else Full)
rule fill(by: 1..=9) = { level = level + by; }
rule drain() = { level = 0; }
test one = { fill(9); assert level == 9; }
";

#[test]
fn a_question_about_traces() {
    let place = Place::new("find", TANK);
    let (code, reply) = place.reply(&["--find", "t.states.last.level == 30"]);
    assert_eq!((code, at(&reply, "result.found")), (Some(0), &Json::Bool(true)));
    // `main.fill(6);`: together they fill it, so none of them can go.
    let calls = ["result.run.start.reached", "result.run.trace"].map(|part| at(&reply, part).as_arr().unwrap());
    let poured = |call: &Json| -> i128 {
        let by = call.as_str().unwrap().strip_prefix("main.fill(").and_then(|c| c.strip_suffix(");"));
        by.unwrap_or_else(|| panic!("{call}")).parse().unwrap()
    };
    assert_eq!(calls.into_iter().flatten().map(poured).sum::<i128>(), 30, "{reply}");
    // A trace without a third call is not one of which this is true.
    let (code, reply) = place.reply(&["--find", "t.steps[2].after.level == 3"]);
    assert_eq!((code, at(&reply, "result.found")), (Some(0), &Json::Bool(true)));
    assert_eq!(place.reply(&["--find", "t.states[99].level == 1"]).0, Some(1), "no trace is as long");
    // The guard lets nobody there.
    let (code, reply) = place.reply(&["--find", "t.states.any(w => w.level > 30)", "--traces", "20"]);
    assert_eq!((code, at(&reply, "result.found")), (Some(1), &Json::Bool(false)));
    assert_eq!(at(&reply, "result.traces").as_int(), Some(20));
    let out = place.test(&["--find", "t.states.any(w => w.level > 30)"]).output().unwrap();
    assert_eq!(String::from_utf8(out.stdout).unwrap(), "none in 200 traces of up to 40 steps\n");
    // What is no question about a trace says why.
    let (code, reply) = place.reply(&["--find", "t.states.last.levle == 3"]);
    assert_eq!(code, Some(1));
    assert!(!at(&reply, "diagnostics").as_arr().unwrap().is_empty(), "{reply}");
    // One whose answer stops with an error has none, whatever the run was.
    let (code, reply) = place.reply(&["--find", &format!("t.states.last.level * {} == 1", i128::MAX)]);
    assert_eq!(
        (code, at(&reply, "ok"), at(&reply, "result").get("found")),
        (Some(1), &Json::Bool(false), None),
        "{reply}"
    );
    let (_, reply) = place.reply(&["--find", "true", "--in", "tank"]);
    assert_eq!(at(&reply, "result.why").as_str(), Some("no module \"tank\" with rules; there are: main"));
}

/// A rule with a body in C is not called, which the reply says: with it there could be such a run.
#[test]
fn a_question_that_leaves_a_rule_out() {
    let place = Place::new("left-out", &format!("{TANK}rule flush() = foreign c \"tank#flush\";\n"));
    let (_, reply) = place.reply(&["--find", "t.states.last.level > 30", "--traces", "5"]);
    assert_eq!(at(&reply, "result.notCalled").to_string(), "[\"flush\"]");
}

#[test]
fn a_counterexample_by_its_handle() {
    let wrong = format!("{TANK}law half(t: Trace[fill]) = t.states.all(w => w.level < 15);\n");
    let place = Place::new("replay", &wrong);
    let (_, reply) = place.reply(&["half"]);
    let shown = &at(&reply, "diagnostics").as_arr().unwrap()[0];
    let handle = at(shown, "counterexample.replay").as_str().unwrap().to_string();
    let (code, again) = place.reply(&["--replay", &handle]);
    assert_eq!((code, at(&again, "result.breaks")), (Some(1), &Json::Bool(true)));
    let same = &at(&again, "diagnostics").as_arr().unwrap()[0];
    assert_eq!(at(same, "counterexample.trace"), at(shown, "counterexample.trace"));
    place.write(&wrong.replace("< 15", "< 40"));
    let (code, mended) = place.reply(&["--replay", &handle]);
    assert_eq!((code, at(&mended, "result.breaks")), (Some(0), &Json::Bool(false)));
    // Another program has no such rule, and nothing has that handle.
    place.write(&wrong.replace("fill", "pour"));
    let (code, gone) = place.reply(&["--replay", &handle]);
    assert_eq!(code, Some(1));
    assert!(at(&gone, "result.why").as_str().unwrap().contains("does not have any more"), "{gone}");
    let (_, unknown) = place.reply(&["--replay", "c:000000"]);
    assert_eq!(at(&unknown, "result.why").as_str(), Some("nothing has the handle `c:000000`"));
}

#[test]
fn what_no_check_came_to() {
    let place = Place::new("coverage", TANK);
    let (code, reply) = place.reply(&["--coverage"]);
    assert_eq!(code, Some(0), "it is no failure");
    let of = |part: &str| {
        let all = at(&reply, &format!("result.uncovered.{part}")).as_arr().unwrap();
        all.iter()
            .map(|u| format!("{} {}", at(u, "decl").as_str().unwrap(), at(u, "missing").as_str().unwrap()))
            .collect::<Vec<_>>()
    };
    assert_eq!(of("bodies"), ["main.drain run"]);
    assert_eq!(of("guards"), ["main.fill refused", "main.fill last that holds"]);
    assert_eq!(of("branches"), Vec::<String>::new());
    // It is what this run came to, so nothing is taken from another.
    let (_, again) = place.reply(&["--coverage"]);
    assert_eq!(at(&again, "result.cost.ran").as_int(), Some(1));
}

/// The corpus program goes every way. With one of its tests taken away, what only that test did is missing.
#[test]
fn what_one_test_alone_came_to() {
    let whole = include_str!("../../../corpus/verbs-edges/edges.slg");
    let place = Place::new("edges", whole);
    let missing = || -> Vec<String> {
        let (code, reply) = place.reply(&["--coverage"]);
        assert_eq!(code, Some(0), "{reply}");
        let parts = at(&reply, "result.uncovered").as_obj().unwrap();
        let all = parts.iter().flat_map(|(_, part)| part.as_arr().unwrap());
        let text = |u: &Json, key: &str| at(u, key).as_str().unwrap().to_string();
        all.map(|u| format!("{} {}: {}", text(u, "what"), text(u, "text"), text(u, "missing"))).collect()
    };
    assert_eq!(missing(), Vec::<String>::new());
    let without = |name: &str| {
        let from = whole.find(&format!("test {name} ")).unwrap();
        let to = from + whole[from..].find("\n}\n").unwrap() + 3;
        format!("{}{}", &whole[..from], &whole[to..])
    };
    place.write(&without("one_drop_too_many"));
    assert_eq!(missing(), ["guard level + by <= MOST: refused"]);
    place.write(&without("fill_to_the_last_drop"));
    assert_eq!(missing(), ["edge level + by <= MOST: last that holds"]);
    place.write(&without("a_closed_room_stays_closed").replace("@given(room -> Closed)\n", ""));
    assert_eq!(missing(), ["arm Closed => Closed;: taken"]);
}
