//! What `spec-lang test` can be asked besides whether all is well: some checks, many seeds, another language.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_wire::Json;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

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

/// A rule that no law runs is named, once all is green: also one that a timer calls and a trace leaves out.
#[test]
fn a_rule_that_no_law_runs() {
    let program = |traced: &str| {
        format!(
            "state n: Int = 0;\nstate seen: Int = 0;\nrule add(k: Int) = {{ n = n + k; }}\n\
             @uses(n.write)\npub rule up() = {{ add(1); }}\n@on(every(1h))\nrule tick() = {{ n = 0; }}\n@uses(n.read)\npub rule read() -> Int = n;\n\
             test ups = {{ up(); assert read() == 1; }}\nlaw kept(t: Trace[{traced}]) = t.states.all(w => w.seen == 0);\n"
        )
    };
    let place = Place::new("no-law", &program("up"));
    let said = |args: &[&str]| {
        let (_, reply) = place.reply(args);
        at(&reply, "result").get("noLawRuns").map(Json::to_string)
    };
    // What a traced rule calls runs with it, and what writes nothing has nothing to lose.
    assert_eq!(said(&[]).as_deref(), Some(r#"["main.tick"]"#));
    assert_eq!(said(&["ups"]), None, "the law was not asked");
    let text = String::from_utf8(place.test(&["--deny", "warnings"]).output().unwrap().stdout).unwrap();
    let line = "no law runs `main.tick`: only a test can turn red for it. A law over `Trace[n]` runs every rule that writes `n`";
    assert!(text.ends_with(&format!("{line}\n")), "{text}");
    for traced in ["up | tick", "n"] {
        place.write(&program(traced));
        assert_eq!(said(&[]), None, "{traced}");
    }
    place.write(&program("up").replace("w.seen == 0", "w.seen == 1"));
    assert_eq!(said(&[]), None, "what is red comes first");
}

/// A rule whose guard refuses nearly every call that a law makes is named, with how often it was accepted: the law is
/// green, and hardly saw it do anything.
#[test]
fn a_rule_that_is_seldom_accepted() {
    let program = |guard: &str| {
        format!(
            "state n: 0..=9 = 0;\nrule up() = {{ n = (n + 1).min(9); }}\n{guard}rule clear(code: 0..=9999) = {{ n = 0; }}\n\
             test clears = {{ up(); clear(4007); assert n == 0; }}\nlaw kept(t: Trace[n]) = t.states.all(w => w.n <= 9);\n"
        )
    };
    let place = Place::new("seldom", &program("@guard(code mod 1000 == 7 else Wrong)\n"));
    let said = |args: &[&str]| at(&place.reply(args).1, "result").get("seldomAccepted").cloned();
    let rows = said(&[]).unwrap();
    let [row] = rows.as_arr().unwrap() else { panic!("{rows}") };
    assert_eq!(at(row, "rule").as_str(), Some("main.clear"));
    let count = |key: &str| at(row, key).as_int().unwrap();
    assert!(0 < count("accepted") && count("accepted") < count("traces"), "{row}");
    assert_eq!(said(&["clears"]), None, "the law was not asked");
    let text = String::from_utf8(place.test(&["--deny", "warnings"]).output().unwrap().stdout).unwrap();
    let line = text.lines().last().unwrap();
    assert!(line.starts_with("accepted less than once a trace: `main.clear` "), "{text}");
    place.write(&program(""));
    assert_eq!(said(&[]), None);
}

/// `--find` calls what somebody outside may call: a helper gets from its callers what it is called with.
#[test]
fn a_search_begins_at_what_can_be_called() {
    let place = Place::new(
        "callable",
        "state n: 0..=9 = 0;\nrule set(k: Int) = { n = k; }\n@guard(k < 9 else Big)\n@uses(n.write)\npub rule put(k: 0..=99) = { set(k); }\n",
    );
    let (code, reply) = place.reply(&["--find", "t.states.any(w => w.n == 7)"]);
    assert_eq!(code, Some(0), "{reply}");
    assert_eq!(at(&reply, "result.run.trace").to_string(), r#"["main.put(7);"]"#);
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

/// Seats that count every member as an owner: too rare a mistake for one seed to be sure of.
#[test]
fn more_seeds_find_what_one_may_miss() {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/p01-seat-limits");
    let place = Place::new("rare", "");
    fs::remove_file(place.0.join("src/main.slg")).unwrap();
    for file in ["seats.slg", "laws.slg"] {
        let text = fs::read_to_string(corpus.join(file)).unwrap();
        let broken = text.replace("it.key.org == org and it.value == Owner", "it.key.org == org");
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

/// What `src/README.md` quotes is what is said. The law that somebody says yes to stands in the file, with their reason, and
/// is not offered again.
#[test]
fn what_was_always_so_is_offered_and_written() {
    let laws = |dir: &Path, args: &[&str]| {
        let mut laws = Command::new(env!("CARGO_BIN_EXE_spec-lang"));
        let out = laws.arg("laws").args(args).arg("--no-cache").current_dir(dir).output().unwrap();
        (out.status.code(), String::from_utf8(out.stdout).unwrap() + &String::from_utf8(out.stderr).unwrap())
    };
    let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("quoted");
    let (code, said) = laws(&here, &["balance.slg"]);
    assert_eq!((code, said.as_str()), (Some(0), include_str!("../quoted/laws.txt")), "{said}");

    // Whoever says yes comes to the same offers.
    let (_, said) = laws(&here, &["balance.slg", "--traces", "100", "--seed", "3", "--jobs", "2", "--steps", "20"]);
    assert!(
        said.contains("yes      spec-lang laws balance.slg --seed 3 --traces 100 --steps 20 --write 1\n"),
        "{said}"
    );

    let program = include_str!("../quoted/balance.slg");
    let place = Place::new("laws", &format!("{program}\ntest nobody_moves = {{ assert balance[Ana] == 9; }}\n"));
    let there = place.0.join("src");
    let (code, said) = laws(&there, &["main.slg"]);
    assert!(code == Some(1) && said.contains("main.nobody_moves is red"), "a red check comes first: {said}");
    place.write(program);
    let (code, said) = laws(&there, &["main.slg", "--write", "9"]);
    assert!(code == Some(1) && said.contains("--write 9: there are"), "{said}");
    let why = ["main.slg", "--write", "1", "--why", "no money comes or goes"];
    let (code, said) = laws(&there, &why);
    assert_eq!((code, said.as_str()), (Some(0), "main.balance_is_conserved is written\n"));
    let whole = fs::read_to_string(there.join("main.slg")).unwrap();
    assert!(whole.contains("@why(\"no money comes or goes\")\nlaw balance_is_conserved("), "{whole}");
    assert_eq!(place.reply(&[]).0, Some(0));
    assert!(!laws(&there, &["main.slg"]).1.contains("never changes"));
}
