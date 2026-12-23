//! `spec-lang run` and `spec-lang repl`: what a call answers, what it changes, and what is said of one that is none.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_wire::Json;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Exit code and both outputs of a command that gets `typed` on its standard input.
fn told(dir: &Path, args: &[&str], typed: &str) -> (i32, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_spec-lang"));
    command.args(args).current_dir(dir).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().unwrap();
    child.stdin.take().unwrap().write_all(typed.as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    (out.status.code().unwrap(), String::from_utf8([out.stdout, out.stderr].concat()).unwrap())
}

fn run(dir: &Path, args: &[&str]) -> (i32, String) {
    told(dir, &[&["run"], args].concat(), "")
}

/// A project as `init` makes it, with an app.
fn shop(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("run-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    assert_eq!(told(&dir, &["init", "shop", "--app", "cli"], "").0, 0);
    dir.join("shop")
}

#[test]
fn a_call_says_what_it_answers_and_changes() {
    let dir = shop("call");
    let bought = "buy(Ana) -> 1\n  cards[Ana]: absent -> 1\n";
    assert_eq!(run(&dir, &["cards.buy", "ana"]), (0, bought.into()));
    assert_eq!(run(&dir, &["buy", "Ana", "--in", "cards"]), (0, bought.into()));
    assert_eq!(run(&dir, &["cards.buy(Ana)"]), (0, bought.into()));
    assert_eq!(run(&dir, &["cards.join", "ana", "bob"]), (0, "join(Ana, to: Bob) -> fail NoCard\n".into()));
    let several = "buy(Ana); buy(Bob); join(Ana, to: Bob); cards; cards.values.sum() * 2";
    let (code, said) = run(&dir, &[several, "--in", "cards"]);
    assert_eq!(code, 0);
    assert!(said.contains("join(Ana, to: Bob) -> 2\n  cards[Ana]: 1 -> absent\n  cards[Bob]: 1 -> 2\n"), "{said}");
    assert!(said.ends_with("cards -> Map(Bob -> 2)\ncards.values.sum() * 2 -> 4\n"), "{said}");
}

/// As its user calls it, with what that user reads.
#[test]
fn an_app_is_asked_by_its_commands() {
    let dir = shop("app");
    let (code, said) = run(&dir, &["Shop", "buy", "ana"]);
    assert_eq!((code, said.lines().last()), (0, Some("  out.sent: \"Ana has 1\"")), "{said}");
    assert!(run(&dir, &["Shop"]).1.contains("which command of Shop? buy, join"));
    assert!(run(&dir, &["Shop", "sell"]).1.contains("Shop has no command `sell`: buy, join"));
}

#[test]
fn what_cannot_run_says_why() {
    let dir = shop("wrong");
    let why = |args: &[&str]| {
        let (code, said) = run(&dir, args);
        assert_eq!(code, 1, "{args:?}: {said}");
        said
    };
    assert_eq!(why(&["buy", "ana"]), "error: `buy` is not one name; candidates: app.buy, cards.buy\n");
    assert!(why(&["cards.byu", "ana"]).ends_with("did you mean `cards.buy`?\n"));
    assert_eq!(why(&["cards.buy", "eve"]), "error: `eve` is no Person: one of Ana, Bob, Cleo\n");
    assert_eq!(why(&["cards.join", "ana"]), "error: `join` takes from: Person, to: Person\n");
    assert!(why(&["cards.Person", "ana"]).contains("a rule, a fn, a state or a const is run"));
    let unknown = why(&["cards.buy(Ana); buy(Eve)"]);
    assert!(unknown.contains("no `Eve` in scope\n  --> <run>:1:"), "{unknown}");
    assert!(why(&["cards.buy(Ana"]).contains("error[E-PARSE]"));
    assert!(why(&["cards.buy(Ana) -> 5"]).contains("expected 5, found 1"));
    std::fs::write(dir.join("more.slg"), "fn f() -> Int = nope;\n").unwrap();
    assert!(why(&["cards.buy", "ana"]).contains("more.slg:1:17"));
}

#[test]
fn a_text_has_its_quotes_and_a_run_leaves_nothing() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("run-text");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let text = "state notes: List[Text] = [];\n\nrule note(text: Text, twice: Bool = false) = {\n  notes.push(text);\n}\n\n\
                fn less(n: Int) -> Int = n - 1;\n";
    std::fs::write(dir.join("a.slg"), text).unwrap();
    let noted = "note(\"buy {x} milk\")\n  notes: [] -> [\"buy {x} milk\"]\n".replace('{', "\\{");
    assert_eq!(run(&dir, &["note", "buy {x} milk"]), (0, noted.clone()));
    assert_eq!(run(&dir, &["note \"buy {x} milk\""]), (0, noted));
    assert_eq!(run(&dir, &["less", "-7"]), (0, "less(-7) -> -8\n".into()));
    assert_eq!(run(&dir, &["a.slg", "notes"]), (0, "notes -> []\n".into()));
    assert_eq!(std::fs::read_to_string(dir.join("a.slg")).unwrap(), text);
}

#[test]
fn a_run_is_one_object_when_asked() {
    let (code, said) = run(&shop("json"), &["cards.buy", "ana", "--json"]);
    let reply = Json::parse(&said).unwrap();
    assert_eq!((code, reply.get("ok").and_then(Json::as_bool)), (0, Some(true)));
    let did = r#""did":[{"ran":"buy(Ana)","answer":"1","changed":["cards[Ana]: absent -> 1"]}]"#;
    assert!(said.contains(did), "{said}");
}

/// Each line behind those before it; one that goes wrong is not kept.
#[test]
fn a_session_goes_on_and_ends_as_a_test() {
    let dir = shop("repl");
    let typed = "buy ana\nbuy eve\nbuy(Bob)\njoin ana bob\n:undo\nlet n = cards.size\nassert n == 3\ncards\n:test\n:quit\nbuy ana\n";
    let (code, said) = told(&dir, &["repl", "--in", "cards"], typed);
    assert_eq!(code, 0);
    let test = said.split_once("test tried = {").map(|(_, t)| format!("test tried = {{{t}")).unwrap();
    let test = test.split_inclusive('\n').take_while(|l| *l != "}\n").collect::<String>() + "}\n";
    let steps = "test tried = {\n  buy(Ana) -> 1;\n  buy(Bob) -> 1;\n  let n = cards.size;\n  cards -> Map(Ana -> 1, Bob -> 1);\n}\n";
    assert_eq!(test, steps, "{said}");
    let program = std::fs::read_to_string(dir.join("cards.slg")).unwrap();
    std::fs::write(dir.join("cards.slg"), format!("{program}\n{test}")).unwrap();
    let (code, report) = told(&dir, &["test", "cards.tried", "--no-cache"], "");
    assert_eq!(code, 0, "{report}");
}
