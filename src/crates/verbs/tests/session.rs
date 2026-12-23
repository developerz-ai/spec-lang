//! A session: edits that wait, their undo, and what happens when somebody else writes meanwhile.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use spec_lang_cache::Store;
use spec_lang_testing::Config;
use spec_lang_verbs::edit::Request;
use spec_lang_verbs::session::{Asked, Session};
use spec_lang_verbs::{Overlay, Project, Reply};
use spec_lang_wire::Json;
use std::path::{Path, PathBuf};

const COUNT: &str = "\
state count: Int = 0;

rule more() = {
  count = count + 1;
}

rule less() = {
  count = count - 1;
}

test one = {
  more();
  assert count == 1;
}
";

/// A project in a directory of its own, and a session on it.
struct World {
    dir: PathBuf,
    session: Session,
}

impl World {
    fn new(name: &str) -> World {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("session-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("m.slg"), COUNT).unwrap();
        World { dir, session: Session::new(Some("a".into())) }
    }

    fn ask(&mut self, undo: usize, edits: &str, write: bool) -> Reply {
        let request = (!edits.is_empty()).then(|| {
            let json = Json::parse(&format!(r#"{{"edits":[{edits}]}}"#)).unwrap();
            Request::read(json.as_obj().unwrap()).unwrap()
        });
        let config = Config { runs: 3, traces: 3, steps: 3, jobs: 1, ..Config::default() };
        // Every call reads the project anew, as a server does.
        let mut project = Project::open(&self.dir).unwrap();
        self.session.ask(&mut project, &Asked { undo, request, write }, config, &Store::Off)
    }

    fn disk(&self) -> String {
        std::fs::read_to_string(self.dir.join("m.slg")).unwrap()
    }

    /// The text the session has.
    fn text(&self) -> String {
        let unwritten: Overlay = self.session.unwritten();
        unwritten.get(Path::new("m.slg")).cloned().flatten().unwrap_or_else(|| self.disk())
    }
}

fn get<'a>(reply: &'a Reply, path: &[&str]) -> Option<&'a Json> {
    let (first, rest) = path.split_first().unwrap();
    rest.iter().try_fold(reply.result.get(first)?, |j, key| j.get(key))
}

fn said(reply: &Reply) -> String {
    Json::from(reply.clone().json()).to_string()
}

const TWO: &str = r#"{"op":"replace","target":"more","at":"body","with":"{ count = count + 2; }"}"#;
const BY_TWO: &str = r#"{"op":"replace","target":"one","at":"body.stmt[1]","with":"assert count == 2;"}"#;
const RENAME: &str = r#"{"op":"rename","target":"count","to":"total"}"#;

#[test]
fn edits_wait_until_they_are_written() {
    let mut w = World::new("wait");
    let red = w.ask(0, TWO, false);
    assert!(!red.ok, "{}", said(&red));
    assert_eq!(get(&red, &["session", "edits"]), Some(&Json::from(1)));
    assert_eq!((w.disk().as_str(), get(&red, &["written"])), (COUNT, Some(&Json::from(false))));
    let green = w.ask(0, BY_TWO, false);
    assert!(green.ok, "{}", said(&green));
    assert_eq!(w.disk(), COUNT);
    let written = w.ask(0, "", true);
    assert_eq!(get(&written, &["written"]), Some(&Json::from(true)));
    assert_eq!(get(&written, &["session", "edits"]), Some(&Json::from(0)));
    assert_eq!(w.disk(), COUNT.replace("+ 1", "+ 2").replace("== 1", "== 2"));
}

#[test]
fn undo_takes_back_the_last_requests() {
    let mut w = World::new("undo");
    w.ask(0, TWO, false);
    let two = w.text();
    w.ask(0, RENAME, false);
    assert!(w.text().contains("total + 2"));
    let back = w.ask(1, "", false);
    assert_eq!((w.text(), get(&back, &["session", "edits"])), (two, Some(&Json::from(1))));
    // In one call: the last one is taken back and another made.
    w.ask(1, RENAME, false);
    assert!(w.text().contains("total + 1"), "{}", w.text());
    w.ask(9, "", false);
    assert_eq!((w.text().as_str(), w.session.unwritten()), (COUNT, Overlay::new()));
}

/// A text with an error stays in the session, so that the author mends it instead of sending it again; it is not
/// written before.
#[test]
fn an_edit_with_an_error_is_mended_not_made_again() {
    let mut w = World::new("mend");
    let new = r#"{"op":"add","target":"m","with":"rule twice() = {\n  more();\n  mroe();\n}"}"#;
    let reply = w.ask(0, new, true);
    assert!(!reply.ok);
    assert_eq!(get(&reply, &["session", "edits"]), Some(&Json::from(1)));
    assert_eq!(w.disk(), COUNT);
    assert!(!w.ask(0, "", true).ok, "a session with an error is not written");
    let mended = w.ask(0, r#"{"op":"replace","target":"twice","at":"body.stmt[1]","with":"more();"}"#, true);
    assert!(mended.ok, "{}", said(&mended));
    assert!(w.disk().contains("rule twice() = {\n  more();\n  more();\n}"), "{}", w.disk());
}

/// Somebody writes another declaration of the same file: both stay.
#[test]
fn an_edit_is_made_again_on_a_file_that_somebody_else_wrote() {
    let mut w = World::new("rebase");
    w.ask(0, RENAME, false);
    w.ask(0, TWO.replace("count", "total").as_str(), false);
    let other = COUNT.replace("count - 1", "count - 3");
    std::fs::write(w.dir.join("m.slg"), &other).unwrap();
    let reply = w.ask(0, "", true);
    assert_eq!(get(&reply, &["session", "rebased"]), Some(&Json::from(true)), "{}", said(&reply));
    let want = other.replace("count", "total").replace("total + 1", "total + 2");
    assert_eq!(w.disk(), want);
}

/// Somebody writes the declaration that the session changed: nothing is lost on either side until the author decides.
#[test]
fn an_edit_of_what_somebody_else_wrote_waits_for_its_author() {
    let mut w = World::new("conflict");
    w.ask(0, r#"{"op":"replace","target":"less","at":"body","with":"{ count = 0; }"}"#, false);
    w.ask(0, TWO, false);
    let other = COUNT.replace("count + 1", "count + 5");
    std::fs::write(w.dir.join("m.slg"), &other).unwrap();
    let kept = w.session.unwritten();
    for _ in 0..2 {
        let reply = w.ask(0, "", true);
        let said = said(&reply);
        assert!(
            said.contains("E-STALE") && said.contains("edit 2 of this session") && said.contains("count + 5"),
            "{said}"
        );
        assert_eq!((w.disk(), w.session.unwritten()), (other.clone(), kept.clone()));
    }
    let reply = w.ask(1, "", true);
    assert!(get(&reply, &["session", "rebased"]).is_some(), "{}", said(&reply));
    assert_eq!(w.disk(), other.replace("count = count - 1", "count = 0"));
}

/// The author went by a declaration they were shown; without a word from them it is the base of their edit.
#[test]
fn an_edit_goes_by_what_its_author_was_shown() {
    let mut w = World::new("shown");
    w.ask(0, r#"{"op":"replace","target":"less","with":"@why(\"back\")"}"#, true);
    // Its own rename changes what it says, and the author knows.
    w.ask(0, RENAME, true);
    assert!(w.ask(0, r#"{"op":"replace","target":"less","at":"body.stmt[0]","with":"total = 1;"}"#, true).ok);
    std::fs::write(w.dir.join("m.slg"), w.disk().replace("total = 1;", "total = 7;\n  total = total + 1;")).unwrap();
    let edit = r#"{"op":"replace","target":"less","at":"body.stmt[0]","with":"total = 2;"}"#;
    let reply = w.ask(0, edit, true);
    assert!(!reply.ok);
    let reply = said(&reply);
    assert!(reply.contains("E-STALE") && reply.contains("total = 7;"), "{reply}");
    // Now they have read it.
    assert!(w.ask(0, edit, true).ok);
    assert!(w.disk().contains("total = 2;\n  total = total + 1;"), "{}", w.disk());
}

#[test]
fn the_same_error_again_is_said_to_be_the_same_and_its_lesson_is_taught_once() {
    let mut w = World::new("again");
    let reds: Vec<String> = ["+ 2", "+ 3", "+ 4"].map(|n| said(&w.ask(0, &TWO.replace("+ 2", n), false))).to_vec();
    let has = |what: &str| reds.iter().map(|r| r.contains(what)).collect::<Vec<_>>();
    assert_eq!(has("2 edits in a row"), [false, true, false], "{reds:#?}");
    assert_eq!(has("3 edits in a row"), [false, false, true], "{reds:#?}");
    assert_eq!(has("\"lesson\""), [true, false, false], "{reds:#?}");
}

/// The name of a component is a type and its rows: a rename finds it in an effect too.
#[test]
fn a_component_is_renamed_in_the_effects_that_name_it() {
    let rows = "\
use game;

component Pos(x: Int);

system move(pos: mut Pos) = {
  pos.x = pos.x + 1;
}

@uses(Pos.write)
rule step() = {
  move();
}

@given(Pos[Id(1)] -> Pos(0))
test once = {
  step();
  assert Pos[Id(1)] == Pos(1);
}
";
    let mut w = World::new("component");
    std::fs::write(w.dir.join("m.slg"), rows).unwrap();
    let reply = w.ask(0, r#"{"op":"rename","target":"Pos","to":"Place"}"#, true);
    assert!(reply.ok, "{}", said(&reply));
    assert_eq!(w.disk(), rows.replace("Pos", "Place"));
}
