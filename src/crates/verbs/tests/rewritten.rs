//! What a request writes anew may mean something else; what it leaves as it is may not.

#![allow(clippy::unwrap_used)]

use spec_lang_cache::Store;
use spec_lang_verbs::edit::{Request, accept};
use spec_lang_verbs::{Overlay, Project};
use spec_lang_wire::Json;
use std::fs;
use std::path::Path;

const DOORS: &str = "\
type Door(open: Bool, turns: Int = 0) {
  fn turned(d: Door) -> Door = d.with(open: not d.open);
  fn twice(d: Door) -> Door = turned(turned(d));
}

fn shown() -> Text = \"{Set(1)}\";

test it_turns = {
  assert Door(true).turned() == Door(false) and Door(true).twice() == Door(true);
  assert shown() == \"Set(1)\";
}
";

/// Why `op` on `target` with these words is refused, if it is.
fn refused(op: &str, target: &str, with: &str) -> Option<String> {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("rewritten-{op}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("doors.slg"), DOORS).unwrap();
    let project = Project::open(&dir).unwrap();
    let text = format!(r#"{{"edits":[{{"op":"{op}","target":"{target}","with":{}}}]}}"#, Json::from(with));
    let request = Request::read(Json::parse(&text).unwrap().as_obj().unwrap()).unwrap();
    let why = accept(&project, &Overlay::new(), &request, &Store::Off).err();
    fs::remove_dir_all(&dir).unwrap();
    why.map(|w| w.errors.iter().map(|d| d.message.as_str()).collect::<Vec<_>>().join("; "))
}

#[test]
fn a_type_is_replaced_with_the_members_in_its_braces() {
    let with = DOORS.split("\n\n").next().unwrap().replace("not d.open", "not d.open, turns: d.turns + 1");
    assert_ne!(with, DOORS.split("\n\n").next().unwrap());
    assert_eq!(refused("replace", "doors.Door", &with), None);
}

#[test]
fn a_name_of_the_core_that_somebody_uses_is_not_given_to_another_thing() {
    let why = refused("add", "doors", "type Set(n: Int);");
    assert!(why.as_ref().is_some_and(|w| w.starts_with("`doors.shown` would mean something else")), "{why:?}");
}
