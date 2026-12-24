//! `spec-lang retrace` from a shell: the calls of an app, made again.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_wire::Json;
use std::path::{Path, PathBuf};
use std::process::Command;

const BANK: &str = "\
type Account(who: Text, holds: Int, since: Time);
state accounts: Map[Text, Account];
state opened: Int = 0;

rule open(who: Text) -> Int = {
  accounts[who] = Account(who, holds: 0, since: now());
  opened = opened + 1;
  return opened;
}

@guard(who in accounts else Unknown)
rule put(who: Text, by: Int = 1) = { accounts[who].holds = accounts[who].holds + by; }

@guard(who in accounts else Unknown)
rule take(who: Text, by: Int) -> Int = {
  accounts[who].holds = accounts[who].holds - by;
  return accounts[who].holds;
}

@guard(who in accounts else Unknown)
rule close(who: Text) = { accounts.remove(who); }

rule rename(@pii who: Text) = { }

law never_below(t: Trace[put | take]) = t.states.all(w => w.accounts.values.all(a => a.holds >= 0));
law never_many(t: Trace[take]) = t.states.all(w => w.opened < 3);
law one_each(t: Trace[open | close], who: Text) =
  t.steps.all(s => who == s.event.who or (who in s.before.accounts) == (who in s.after.accounts));
";

const EMPTY: &str = r#"{"world":{"version":1,"opened":0,"accounts":[]}}"#;

fn log(name: &str, lines: &[&str]) -> (PathBuf, String) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("retrace").join(name);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("bank.slg"), BANK).unwrap();
    std::fs::write(dir.join("calls.jsonl"), lines.join("\n") + "\n").unwrap();
    (dir, "calls.jsonl".into())
}

fn run(dir: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_spec-lang"));
    let out = command.arg("retrace").args(args).current_dir(dir).output().unwrap();
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    (out.status.code(), text(&out.stdout), text(&out.stderr))
}

fn json(name: &str, lines: &[&str]) -> (Option<i32>, Json) {
    let (dir, log) = log(name, lines);
    let (code, out, err) = run(&dir, &[&log, "--json"]);
    assert_eq!((out.lines().count(), err.as_str()), (1, ""), "{out}");
    (code, Json::parse(&out).unwrap())
}

fn at<'j>(j: &'j Json, path: &str) -> &'j Json {
    path.split('.').fold(j, |j, key| j.get(key).unwrap_or_else(|| panic!("no {key} of {path} in {j}")))
}

fn all<'j>(j: &'j Json, path: &str) -> &'j [Json] {
    at(j, path).as_arr().unwrap()
}

/// `test`, put into the program, passes there.
fn passes(name: &str, target: &str, test: &str) {
    assert_eq!(target, "bank");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("retrace").join(name);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("bank.slg"), format!("{BANK}\n{test}")).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_spec-lang"));
    let test = test.split("test ").nth(1).unwrap().split(' ').next().unwrap();
    let out = command.args(["test", "bank.slg", &format!("bank.{test}"), "--no-cache"]).current_dir(&dir).output();
    let out = out.unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
}

#[test]
fn an_app_that_did_what_the_program_says() {
    let lines = [
        EMPTY,
        r#"{"rule":"bank.open","args":{"who":"Ann"},"ok":1,"at":"5000000000","from":"cbf29ce484222325"}"#,
        r#"{"rule":"bank.put","args":{"who":"Ann","by":4},"ok":null,"at":"6000000000"}"#,
        r#"{"rule":"bank.take","args":{"who":"Bob","by":4},"fails":"Unknown","at":"6000000000"}"#,
        r#"{"rule":"bank.take","args":{"who":"Ann","by":3},"ok":1,"at":"7000000000"}"#,
    ];
    let (code, reply) = json("agrees", &lines);
    assert_eq!((code, at(&reply, "ok")), (Some(0), &Json::Bool(true)), "{reply}");
    assert_eq!(at(&reply, "result.verdict"), &Json::from("agrees"));
    assert_eq!((at(&reply, "result.calls"), at(&reply, "result.made")), (&Json::Int(4), &Json::Int(4)));
    let (dir, log) = log("agrees", &lines);
    let (code, out, _) = run(&dir, &[&log]);
    assert_eq!(code, Some(0));
    assert_eq!(out, "4 calls made again: every reply is the program's, 3 laws held\n");
}

/// Every type that a store holds beside the plain ones, as `libs/cli/real/README.md` writes it.
#[test]
fn a_store_with_ids_days_and_amounts() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("retrace").join("typed");
    std::fs::create_dir_all(&dir).unwrap();
    let shop = "\
type Sold(id: Id[Order], on: Date, at: Url, sum: Money[EUR], rate: Decimal[3], seat: u8);
state sold: Map[Id[Order], Sold];

rule sell(id: Id[Order], sum: Money[EUR]) -> Sold = {
  sold[id] = Sold(id, on: date\"2026-12-24\", at: url\"https://a.example/\", sum: sum, rate: 0.125, seat: 7);
  return sold[id];
}

rule price(id: Id[Order]) -> Money[EUR] = sold[id].sum;
";
    std::fs::write(dir.join("shop.slg"), shop).unwrap();
    let one = |id: u32, sum: &str| {
        format!(r#"{{"id":{id},"on":"2026-12-24","at":"https://a.example/","sum":"{sum}","rate":"0.125","seat":7}}"#)
    };
    let calls = |sum: &str| {
        [
            format!(r#"{{"world":{{"version":1,"sold":[{}]}}}}"#, one(3, "-0.05EUR")),
            r#"{"rule":"shop.price","args":{"id":3},"ok":"-0.05EUR"}"#.into(),
            format!(r#"{{"rule":"shop.sell","args":{{"id":4,"sum":"19.90EUR"}},"ok":{}}}"#, one(4, sum)),
        ]
        .join("\n")
    };
    for (sum, code) in [("19.90EUR", 0), ("19.91EUR", 1)] {
        std::fs::write(dir.join("calls.jsonl"), calls(sum) + "\n").unwrap();
        let (got, out, err) = run(&dir, &["calls.jsonl"]);
        assert_eq!((got, err.as_str()), (Some(code), ""), "{out}");
    }
}

/// It says so with a test of what the program does, with the calls that it takes and no other.
#[test]
fn a_reply_that_is_not_the_program_s() {
    let lines = [
        EMPTY,
        r#"{"rule":"bank.open","args":{"who":"Bob"},"ok":1}"#,
        r#"{"rule":"bank.open","args":{"who":"Ann"},"ok":2}"#,
        r#"{"rule":"bank.put","args":{"who":"Bob","by":9},"ok":null}"#,
        r#"{"rule":"bank.put","args":{"who":"Ann","by":4},"ok":null}"#,
        r#"{"rule":"bank.take","args":{"who":"Ann","by":3},"ok":2}"#,
        r#"{"rule":"bank.take","args":{"who":"Eve","by":3},"ok":2}"#,
    ];
    let (code, reply) = json("differs", &lines);
    assert_eq!(code, Some(1), "{reply}");
    let [one, two] = all(&reply, "result.differs") else { panic!("{reply}") };
    assert_eq!((at(one, "line"), at(one, "app"), at(one, "program")), (&Json::Int(6), &"2".into(), &"1".into()));
    assert_eq!(at(one, "call"), &Json::from("take(\"Ann\", by: 3)"));
    let edit = &all(one, "test.edits")[0];
    let test = at(edit, "with").as_str().unwrap();
    assert!(test.contains("take(\"Ann\", by: 3) -> 1") && !test.contains("Bob"), "{test}");
    passes("differs-test", at(edit, "target").as_str().unwrap(), test);
    assert_eq!((at(two, "line"), at(two, "program")), (&Json::Int(7), &"fail Unknown".into()));
    let (dir, log) = log("differs", &lines);
    let shown = r#"
line 6: take("Ann", by: 3)
  app    2
  here   1
  test   add to bank
         test take_works = {
           open("Ann");
           put("Ann", by: 4);
           take("Ann", by: 3) -> 1;
         }
"#;
    assert!(run(&dir, &[&log]).1.starts_with(&shown[1..]));
    assert!(include_str!("../../../README.md").contains(shown), "the example of the documentation");
}

#[test]
fn a_law_that_the_calls_break() {
    let lines = [
        EMPTY,
        r#"{"rule":"bank.open","args":{"who":"Ann"},"ok":1}"#,
        r#"{"rule":"bank.put","args":{"who":"Ann","by":4},"ok":null}"#,
        r#"{"rule":"bank.put","args":{"who":"Ann","by":2},"ok":null}"#,
        r#"{"rule":"bank.take","args":{"who":"Ann","by":7},"ok":-1}"#,
        r#"{"rule":"bank.put","args":{"who":"Ann","by":2},"ok":null}"#,
    ];
    let (code, reply) = json("breaks", &lines);
    assert_eq!(code, Some(1), "{reply}");
    let [broken] = all(&reply, "result.broken") else { panic!("{reply}") };
    assert_eq!((at(broken, "law"), at(broken, "line")), (&"bank.never_below".into(), &Json::Int(5)));
    assert_eq!(at(broken, "call"), &Json::from("take(\"Ann\", by: 7)"));
    let [said] = all(&reply, "diagnostics") else { panic!("{reply}") };
    assert_eq!(at(said, "code"), &Json::from("F-LAW"));
    // The calls that are shown are calls of the log, and no more than it takes.
    let test = at(said, "counterexample.test").as_str().unwrap();
    assert!(test.contains("open(\"Ann\")") && test.contains("take(\"Ann\", by: 7)"), "{test}");
    assert!(!test.contains("put("), "{test}");
    // From a store on that was not empty, they begin in it.
    let store = r#"{"world":{"version":1,"opened":1,"accounts":[{"who":"Ann","holds":5,"since":"0"}]}}"#;
    let (_, reply) =
        json("breaks-from-a-store", &[store, r#"{"rule":"bank.take","args":{"who":"Ann","by":7},"ok":-2}"#]);
    let [said] = all(&reply, "diagnostics") else { panic!("{reply}") };
    let test = at(said, "counterexample.test").as_str().unwrap();
    assert!(test.contains("@given(") && test.contains("holds: 5"), "{test}");
    // A call that a law does not trace may break it, too.
    let open = |who: &str, n: u8| format!(r#"{{"rule":"bank.open","args":{{"who":"{who}"}},"ok":{n}}}"#);
    let take = r#"{"rule":"bank.take","args":{"who":"Ann","by":0},"ok":0}"#;
    let (_, reply) = json("breaks-before", &[EMPTY, &open("Ann", 1), &open("Bob", 2), &open("Eve", 3), take]);
    let [broken] = all(&reply, "result.broken") else { panic!("{reply}") };
    assert_eq!((at(broken, "law"), at(broken, "line")), (&"bank.never_many".into(), &Json::Int(4)));
    // The store that a log begins with may break one already.
    let store = r#"{"world":{"version":1,"opened":1,"accounts":[{"who":"Ann","holds":-1,"since":"0"}]}}"#;
    let (code, reply) = json("broken-store", &[store]);
    assert_eq!(code, Some(1), "{reply}");
    let [broken] = all(&reply, "result.broken") else { panic!("{reply}") };
    assert_eq!((at(broken, "line"), at(broken, "call")), (&Json::Int(1), &Json::Null));
}

/// What was not looked at is said, and is no success.
#[test]
fn calls_that_nobody_can_follow() {
    let ann = r#"{"world":{"version":1,"opened":1,"accounts":[{"who":"Ann","holds":0,"since":"0"}]}}"#;
    let lines = [
        EMPTY,
        r#"{"rule":"bank.open","args":{"who":"Ann"},"ok":1}"#,
        r#"{"rule":"bank.put","args":{"who":"Ann","by":1},"ok":null,"from":"0000000000000000"}"#,
        r#"{"rule":"bank.put","args":{"who":"Ann","by":1},"ok":null}"#,
        ann,
        r#"{"rule":"bank.take","args":{"who":"Ann","by":0},"ok":0}"#,
        r#"{"rule":"bank.rename","args":{},"ok":null,"hidden":["who"]}"#,
    ];
    let (code, reply) = json("gaps", &lines);
    assert_eq!((code, at(&reply, "result.verdict")), (Some(3), &"partly".into()), "{reply}");
    assert_eq!((at(&reply, "result.calls"), at(&reply, "result.made")), (&Json::Int(5), &Json::Int(2)));
    let [read, hidden] = all(&reply, "result.gaps") else { panic!("{reply}") };
    assert_eq!((at(read, "line"), at(read, "calls")), (&Json::Int(3), &Json::Int(2)));
    assert!(at(read, "why").as_str().unwrap().starts_with("the app read another store here"), "{read}");
    assert_eq!((at(hidden, "line"), at(hidden, "calls")), (&Json::Int(7), &Json::Int(1)));
    assert_eq!(at(hidden, "why"), &Json::from("the argument `who` is not shown"));
}

/// The bytes of a store and its hash are those of libs/cli. By it the calls go on behind one that has no values, when that
/// one changed nothing; and an argument that is left out is what its default gives.
#[test]
fn the_hash_of_a_store_is_the_app_s() {
    let store = r#"{"version":1,"opened":1,"accounts":[{"who":"Ann","holds":0,"since":"5"}]}"#;
    let hash = store
        .bytes()
        .chain(*b"\n")
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    let put = format!(r#"{{"rule":"bank.put","args":{{"who":"Ann","by":1}},"ok":null,"at":"6","from":"{hash:016x}"}}"#);
    let open = r#"{"rule":"bank.open","args":{"who":"Ann"},"ok":1,"at":"5"}"#;
    let (code, reply) = json("hash", &[EMPTY, open, &put]);
    assert_eq!(code, Some(0), "{reply}");
    let rename = r#"{"rule":"bank.rename","args":{},"ok":null,"hidden":["who"]}"#;
    let left_out = put.replace(r#","by":1"#, "");
    let (code, reply) = json("hash-hidden", &[EMPTY, open, rename, &left_out]);
    assert_eq!((code, at(&reply, "result.made")), (Some(3), &Json::Int(2)), "{reply}");
    let [hidden] = all(&reply, "result.gaps") else { panic!("{reply}") };
    assert_eq!((at(hidden, "line"), at(hidden, "calls")), (&Json::Int(3), &Json::Int(1)));
}

#[test]
fn what_is_no_log() {
    let (dir, log) = log("no-log", &[EMPTY, "{\"rule\":7}"]);
    let (code, _, err) = run(&dir, &[&log]);
    assert_eq!((code, err.contains("calls.jsonl: line 2: ")), (Some(1), true), "{err}");
    let (code, _, err) = run(&dir, &["none.jsonl"]);
    assert_eq!((code, err.contains("none.jsonl")), (Some(2), true), "{err}");
}

/// The lines that `src/corpus` pins of what the printed apps write, in every language the same, are a log to this command:
/// what they replied is what the program does.
#[test]
fn a_printed_app_writes_what_this_reads() {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let mut ends = Vec::new();
    for app in ["app-visits", "app-accounts"] {
        let runs = std::fs::read_to_string(corpus.join(app).join("runs.txt")).unwrap();
        for case in runs.split("# case: ") {
            let lines: Vec<&str> = case.lines().filter_map(|l| l.strip_prefix("+ ")).collect();
            if lines.is_empty() {
                continue;
            }
            let (dir, log) = log(&format!("{app}-{}", ends.len()), &lines);
            let (code, out, err) = run(&dir, &[&log, corpus.join(app).to_str().unwrap(), "--json"]);
            let reply = Json::parse(&out).unwrap_or_else(|_| panic!("{app}: {out}{err}"));
            assert_eq!(all(&reply, "result.differs"), [], "{app}: {reply}");
            ends.push((app, code));
        }
    }
    // Behind a store that is not shown nobody can follow.
    let hidden = ("app-accounts", Some(3));
    assert_eq!(ends, [("app-visits", Some(0)), hidden, hidden, hidden]);
}
