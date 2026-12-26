//! An edit that gives a sum another variant says which arms take it without naming it.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_cache::Store;
use spec_lang_testing::Config;
use spec_lang_verbs::edit::{Came, Request, edit};
use spec_lang_verbs::{Overlay, Project};
use spec_lang_wire::Json;
use std::fs;
use std::path::Path;

const LIFE: &str = "\
type Life = Queued | Running(until: Int) | Done;
type Way = Up | Down;
type Task(life: Life = Queued, way: Way = Up);

fn late(l: Life, at: Int) -> Bool = match l {
  Running(until) => at >= until;
  _ => false;
}

fn left(l: Life) -> Int = match l {
  Queued => 2;
  Running(_) => 1;
  other => 0;
}

fn whole(l: Life) -> Bool = match l {
  Queued => true;
  Running(_) => true;
  Done => true;
}

fn both(l: Life, w: Way) -> Int = match (l, w) {
  (Done, Up) => 1;
  (_, Down) => 2;
  (Queued, _) => 3;
  _ => 4;
}

fn of(t: Task) -> Int = match t.way {
  Up => 1;
  _ => 2;
}

test each = {
  assert not late(Queued, at: 1) and left(Done) == 0 and whole(Queued);
  assert both(Queued, w: Up) == 3 and of(Task()) == 1;
  match Some(Done) {
    Some(Running(_)) => { assert false; }
    Some(_) => { assert left(Done) == 0; }
    none => { assert false; }
  }
}
";

/// What the reply to `requests`, one after the other on what the last one made, says of the last: whether the program
/// checks, and `variant decl arm` of each arm that takes a new variant.
fn told(name: &str, requests: &[&str]) -> (bool, Vec<String>) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("taken-{name}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("m.slg"), LIFE).unwrap();
    let project = Project::open(&dir).unwrap();
    let mut unwritten = Overlay::new();
    let mut last = None;
    for text in requests {
        let json = Json::parse(text).unwrap();
        let request = Request::read(json.as_obj().unwrap()).unwrap();
        let edited = edit(&project, &unwritten, &request, Config::default(), &Store::Off);
        assert!(!matches!(edited.came, Came::Refused(_)), "{:?}", edited.came);
        unwritten = edited.unwritten.clone();
        last = Some(edited);
    }
    let edited = last.unwrap();
    let reply = edited.reply(Json::from(false));
    let said = reply.result.get("taken").and_then(Json::as_arr).unwrap_or_default();
    let word = |j: &Json, key: &str| j.get(key).unwrap().as_str().unwrap().to_string();
    let said = said.iter().map(|j| ["variant", "decl", "arm"].map(|key| word(j, key)).join(" "));
    (edited.accepted(), said.collect())
}

fn replace(what: &str, with: &str) -> String {
    format!(r#"{{"edits": [{{"op": "replace", "target": "{what}", "with": "{with}"}}]}}"#)
}

#[test]
fn the_arms_that_take_a_new_variant_are_named() {
    let life = replace("m.Life", "type Life = Queued | Running(until: Int) | Paused(until: Int) | Done;");
    let (_, said) = told("new", &[&life]);
    assert_eq!(
        said,
        [
            "m.Life.Paused m.late _ => false;",
            "m.Life.Paused m.left other => 0;",
            "m.Life.Paused m.both (_, Down) => 2;",
            "m.Life.Paused m.both _ => 4;",
            "m.Life.Paused m.each Some(_) => { assert left(Done) == 0; }",
        ]
    );
}

#[test]
fn an_arm_that_is_written_for_it_is_not_in_the_list() {
    let late =
        "fn late(l: Life, at: Int) -> Bool = match l { Running(u) => at >= u; Paused(u) => at >= u; _ => false; }";
    let life = "type Life = Queued | Running(until: Int) | Paused(until: Int) | Done;";
    let both = format!(
        r#"{{"edits": [{{"op": "replace", "target": "m.Life", "with": "{life}"}},
                       {{"op": "replace", "target": "m.late", "with": "{late}"}}]}}"#
    );
    let (_, said) = told("written", &[&both]);
    assert!(!said.is_empty() && !said.iter().any(|s| s.contains("m.late")), "{said:?}");
}

/// The type gets its new name and its new variant at once; the other sum has no news.
#[test]
fn a_sum_is_the_same_under_another_name() {
    let request = r#"{"edits": [{"op": "rename", "target": "m.Way", "to": "Course"},
                                {"op": "replace", "target": "m.Way", "with": "type Course = Up | Down | Level;"}]}"#;
    let (_, said) = told("renamed", &[request]);
    let arms = ["m.both (Queued, _) => 3;", "m.both _ => 4;", "m.of _ => 2;"];
    assert_eq!(said, arms.map(|arm| format!("m.Course.Level {arm}")));
}

#[test]
fn a_renamed_variant_is_no_new_one_and_other_edits_say_nothing() {
    let rename = r#"{"edits": [{"op": "rename", "target": "m.Life", "at": "Done", "to": "Ended"}]}"#;
    assert_eq!(told("variant", &[rename]), (true, Vec::new()));
    let less = replace("m.of", "fn of(t: Task) -> Int = 1;");
    assert_eq!(told("other", &[&less]), (true, Vec::new()));
}

/// The error is mended by the next edit, and by then the variant is no new one.
#[test]
fn a_program_that_does_not_check_says_it_too() {
    let request = r#"{"edits": [{"op": "replace", "target": "m.Way", "with": "type Way = Up | Down | Level;"},
                                {"op": "replace", "target": "m.left", "with": "fn left(l: Life) -> Int = true;"}]}"#;
    let (accepted, said) = told("stopped", &[request]);
    assert_eq!((accepted, said.len()), (false, 3), "{said:?}");
    let mended = replace("m.left", "fn left(l: Life) -> Int = 0;");
    assert_eq!(told("mended", &[request, &mended]), (true, Vec::new()));
}
