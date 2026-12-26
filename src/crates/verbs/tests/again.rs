//! The same error after one edit and another: each time more is said, and nothing that asks for less.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use spec_lang_cache::{Cache, Store};
use spec_lang_testing::Config;
use spec_lang_verbs::Project;
use spec_lang_verbs::edit::Request;
use spec_lang_verbs::session::{Asked, Session};
use spec_lang_wire::Json;
use std::path::{Path, PathBuf};

/// The first diagnostic after each of these bodies of `target`, in one session.
fn after(name: &str, program: &str, target: &str, bodies: &[&str]) -> Vec<Json> {
    let dir: PathBuf = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("again-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/m.slg"), program).unwrap();
    let store = Store::On(Cache::at(&dir.join("cache")));
    let mut session = Session::new(Some("a".into()));
    let mut project = Project::open(&dir.join("src")).unwrap();
    let mut one = |body: &&str| {
        let edit = Json::parse(&format!(
            r#"{{"edits":[{{"op":"replace","target":"{target}","with":{}}}]}}"#,
            Json::from(*body)
        ));
        let request = Some(Request::read(edit.unwrap().as_obj().unwrap()).unwrap());
        let config = Config { jobs: 2, ..Config::default() };
        let reply = session.ask(&mut project, &Asked { undo: 0, request, write: false }, config, &store);
        let reply = Json::from(reply.json());
        let first = reply.get("diagnostics").and_then(Json::as_arr).and_then(<[Json]>::first);
        first.unwrap_or_else(|| panic!("{reply}")).clone()
    };
    bodies.iter().map(&mut one).collect()
}

fn text<'j>(j: &'j Json, key: &str) -> Option<&'j str> {
    j.get(key).and_then(Json::as_str)
}

fn notes(j: &Json) -> String {
    let notes = j.get("notes").and_then(Json::as_arr).unwrap_or_default();
    notes.iter().filter_map(Json::as_str).collect::<Vec<_>>().join("\n")
}

#[test]
fn each_time_more_is_said() {
    let program = "fn price(n: Int) -> Int = n;\ntest ten = { assert price(10) == 90; }\n";
    let wrong = ["n * 8", "n * 10", "n * 8 + 0", "n * 10 + 0"].map(|body| format!("fn price(n: Int) -> Int = {body};"));
    let said = after("more", program, "m.price", &wrong.each_ref().map(String::as_str));
    assert_eq!(text(&said[0], "whole"), None);
    assert_eq!(text(&said[1], "whole"), Some("fn price(n: Int) -> Int = n * 9;"), "{}", said[1]);
    assert_eq!(text(&said[1], "steps"), None);
    assert_eq!(text(&said[2], "steps"), Some("m.price(n: 10)\n  = 80"), "{}", said[2]);
    let asks = |j: &Json| notes(j).contains("stop here and ask");
    assert_eq!(said.iter().map(asks).collect::<Vec<_>>(), [false, false, false, true]);
}

/// Of a member it is the member, which goes in the place of what the edit named, and not its type.
#[test]
fn a_member_is_shown_without_its_type() {
    let program = "type Shop() {\n  fn price(n: Int) -> Int = n;\n  fn free(n: Int) -> Int = n - n;\n}\ntest ten = { assert Shop.price(10) == 90; }\n";
    let wrong = ["n * 8", "n * 10"].map(|body| format!("fn price(n: Int) -> Int = {body};"));
    let said = after("member", program, "m.Shop.price", &wrong.each_ref().map(String::as_str));
    assert_eq!(text(&said[1], "whole"), Some("fn price(n: Int) -> Int = n * 9;"), "{}", said[1]);
}

/// No edit of a known kind mends it. The third time says where the wrong value is made.
#[test]
fn where_a_wrong_value_is_made() {
    let program =
        "fn tax(n: Int) -> Int = n;\nfn sum(n: Int) -> Int = n + tax(n);\ntest total = { assert sum(100) == 119; }\n";
    let wrong = ["n * n + n", "n * n - n", "n * n * n"].map(|body| format!("fn tax(n: Int) -> Int = {body};"));
    let said = after("where", program, "m.tax", &wrong.each_ref().map(String::as_str));
    assert!(said.iter().all(|d| d.get("fixes").is_none()), "{said:?}");
    assert!(!notes(&said[1]).contains("this check passes"), "{}", said[1]);
    let note = "with `119` for `n + tax(n)` at ";
    assert!(notes(&said[2]).contains(note), "{}", said[2]);
}

/// Another counterexample is progress: the count starts again.
#[test]
fn another_counterexample_is_another_error() {
    let program = "state a: Int = 0;
rule up() = { a = a + 1; }
rule down() = { a = a - 1; }
law small(t: Trace[up | down]) = t.states.all(w => -3 < w.a < 3);
";
    let ups = "rule up() = { if a < 2 { a = a + 1; } }";
    let said = after(
        "shape",
        program,
        "m.up",
        &["rule up() = { a = a + 2; }", ups, "rule up() = { if a < 1 { a = a + 1; } }"],
    );
    let calls = |j: &Json| j.get("counterexample").unwrap().get("trace").unwrap().to_string();
    assert!(calls(&said[0]).contains("m.up") && calls(&said[1]).contains("m.down"), "{said:?}");
    let again = |j: &Json| notes(j).contains("in a row");
    assert_eq!(said.iter().map(again).collect::<Vec<_>>(), [false, false, true], "{said:?}");
}

/// An edit is looked at where it changed something, and everywhere once the next one ends the same way.
#[test]
fn a_mistake_somewhere_else() {
    let program =
        "fn rate() -> Int = 8;\nfn price(n: Int) -> Int = n * rate();\ntest ten = { assert price(10) == 90; }\n";
    let same = ["rate() * n", "n * rate() + 0"].map(|body| format!("fn price(n: Int) -> Int = {body};"));
    let said = after("elsewhere", program, "m.price", &same.each_ref().map(String::as_str));
    assert!(said[0].get("fixes").is_none(), "{}", said[0]);
    assert_eq!(text(&said[1], "whole"), Some("fn rate() -> Int = 9;"), "{}", said[1]);
}

/// Of all the expressions that a constant mends, the smallest is the nearest to the mistake.
#[test]
fn the_smallest_expression_is_told() {
    let program = "fn word(n: Int) -> Text = \"{n}\";
fn label(ok: Bool) -> Text = if ok then word(1) else \"no\";
test said = { assert label(true) == \"yes\"; }
";
    let wrong = ["{n}!", "{n}?", "{n}."].map(|text| format!("fn word(n: Int) -> Text = \"{text}\";"));
    let said = after("smallest", program, "m.word", &wrong.each_ref().map(String::as_str));
    assert!(notes(&said[2]).contains("with `\"yes\"` for `\"{n}.\"` at "), "{}", said[2]);
}
