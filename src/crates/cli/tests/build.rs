//! What `spec-lang build` says of an app beside its files: how it is started, and what it forgets.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_wire::Json;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Two apps of one program: the second keeps its states.
const TALLY: &str = "\
use cli;
state marks: Int = 0;
state days: Int = 0;
state most: Int = 9;
@guard(marks < most else Full)
@on(cli(\"mark\"))
rule mark() = { marks = marks + 1; }
@on(cli(\"day\"))
rule day() = { marks = 0; days = days + 1; }
@target(ts)
@bin(\"tally\")
app Forgets(rules: [mark, day]);
@target(ts)
@bin(\"tally\")
@store(file(\"marks.json\"))
app Keeps(rules: [mark, day]);
";

/// What `build` prints of a project into a new directory, and that directory.
fn build(project: &Path, name: &str, flags: &[&str]) -> (String, PathBuf) {
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("build-{name}"));
    let _ = std::fs::remove_dir_all(&out);
    let mut command = Command::new(env!("CARGO_BIN_EXE_spec-lang"));
    let ran = command.arg("build").arg(project).arg("--out").arg(&out).args(flags).output().unwrap();
    assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
    (String::from_utf8(ran.stdout).unwrap(), out)
}

fn project(name: &str, source: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("project-{name}"));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("tally.slg"), source).unwrap();
    dir
}

#[test]
fn an_app_without_a_store_is_printed_and_what_it_forgets_is_said() {
    let (said, out) = build(&project("text", TALLY), "text", &[]);
    let files = said.split_once("  ").unwrap().1.split_once(" files").unwrap().0;
    let out = out.display();
    let lines = [
        format!("tally.Forgets  {files} files -> {out}/Forgets"),
        format!("start it: {out}/Forgets/bin/build && {out}/Forgets/dist/tally"),
        "forgets when it ends: tally.marks, tally.days; `@store(file(\".tally.json\"))` on the app keeps it".into(),
        format!("tally.Keeps  {files} files -> {out}/Keeps"),
        format!("start it: {out}/Keeps/bin/build && {out}/Keeps/dist/tally"),
    ];
    assert_eq!(said.lines().collect::<Vec<_>>(), lines);
}

#[test]
fn the_reply_has_it_in_two_keys() {
    let (said, _) = build(&project("json", TALLY), "json", &["--json"]);
    let reply = Json::parse(&said).unwrap();
    let outputs = reply.get("result").and_then(|r| r.get("outputs")).and_then(Json::as_arr).unwrap();
    let [forgets, keeps] = outputs else { panic!("{said}") };
    assert_eq!(forgets.get("forgets").unwrap().to_string(), r#"["tally.marks","tally.days"]"#);
    assert_eq!(forgets.get("keptBy").and_then(Json::as_str), Some("@store(file(\".tally.json\"))"));
    assert!(keeps.get("forgets").is_none() && keeps.get("keptBy").is_none(), "{said}");
    assert!(reply.get("diagnostics").and_then(Json::as_arr).unwrap().is_empty(), "it is no mistake: {said}");
}

/// The library that listens names the note too.
#[test]
fn a_server_without_a_store_forgets_too() {
    let project = project(
        "server",
        "\
use http;
state marks: Int = 0;
@on(http.post(\"/marks\"))
@access(true)
rule mark() = { marks = marks + 1; }
@target(ts)
@bin(\"wall\")
app Wall(rules: [mark]);
",
    );
    let (said, _) = build(&project, "server", &[]);
    assert!(said.contains("forgets when it ends: tally.marks; `@store(file(\".wall.json\"))`"), "{said}");
}

/// A game begins anew, and one run of the sheet, in a pipe, is one call: their libraries have no note that keeps a state.
#[test]
fn of_an_app_that_is_meant_to_forget_it_is_not_said() {
    for poc in ["sheet", "drone", "platformer", "todo-app"] {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../pocs").join(poc).join("src");
        let (said, _) = build(&source, poc, &[]);
        assert!(!said.contains("forgets"), "{said}");
    }
}
