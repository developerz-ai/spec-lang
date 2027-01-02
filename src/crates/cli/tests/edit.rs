//! `spec-lang edit` on a copy of the todo app: what reaches the disk, and what the reply says about it.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_wire::Json;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// A copy of the todo app.
struct Todo(PathBuf);

impl Todo {
    fn new(name: &str) -> Todo {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("edit-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../pocs/todo-app/src");
        copy(&from, &dir);
        Todo(dir)
    }

    /// Every file and its bytes.
    fn files(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        let mut out = BTreeMap::new();
        let mut dirs = vec![self.0.clone()];
        while let Some(dir) = dirs.pop() {
            for e in std::fs::read_dir(dir).unwrap() {
                let path = e.unwrap().path();
                if path.is_dir() {
                    dirs.push(path);
                } else {
                    out.insert(path.strip_prefix(&self.0).unwrap().to_path_buf(), std::fs::read(&path).unwrap());
                }
            }
        }
        out
    }

    /// The reply to `spec-lang edit <args> --json` with `input`, and the exit code.
    fn edit(&self, args: &[&str], input: &str) -> (Json, i32) {
        let mut child = Command::new(env!("CARGO_BIN_EXE_spec-lang"))
            .arg("edit")
            .arg(&self.0)
            .args(args)
            .args(["--no-cache", "--json", "--runs", "5", "--traces", "5"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
        let out = child.wait_with_output().unwrap();
        (Json::parse(&String::from_utf8(out.stdout).unwrap()).unwrap(), out.status.code().unwrap())
    }
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let path = e.unwrap().path();
        let to = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy(&path, &to);
        } else {
            std::fs::copy(&path, &to).unwrap();
        }
    }
}

/// `result.checks.failed` for `["result", "checks", "failed"]`.
fn get<'a>(reply: &'a Json, path: &[&str]) -> &'a Json {
    path.iter().fold(reply, |j, key| j.get(key).unwrap_or_else(|| panic!("no {key} of {path:?} in {reply}")))
}

fn codes(reply: &Json) -> Vec<&str> {
    let all = get(reply, &["diagnostics"]).as_arr().unwrap();
    all.iter().map(|d| get(d, &["code"]).as_str().unwrap()).collect()
}

/// A stricter guard that a law, a property and cases still accept; one that breaks what a test says is written too,
/// for the test may be what is wrong.
#[test]
fn an_edit_is_written_when_its_program_checks_and_the_reply_has_what_came_of_it() {
    let todo = Todo::new("written");
    let (reply, code) = todo.edit(&["--add", "board.rename", "--at", "guard", "--with", "no != 7 else Unlucky"], "");
    assert_eq!(code, 0, "{reply}");
    assert_eq!(get(&reply, &["result", "written"]), &Json::from(true));
    assert_eq!(get(&reply, &["result", "checks", "failed"]), &Json::from(0));
    let board = String::from_utf8(todo.files()[Path::new("todo/board.slg")].clone()).unwrap();
    assert!(board.contains("no != 7 else Unlucky"), "{board}");

    let (reply, code) =
        todo.edit(&["--replace", "board.next_no", "--with", "state next_no: Int where self > 0 = 5;"], "");
    assert_eq!((code, get(&reply, &["result", "written"])), (1, &Json::from(true)), "{reply}");
    let red = get(&reply, &["result", "checks", "red"]).as_arr().unwrap();
    assert_eq!(get(&reply, &["result", "checks", "failed"]), &Json::from(red.len()));
    for check in red {
        // Each points at its diagnostic, which has the counterexample or the values.
        let i = usize::try_from(get(check, &["diagnostic"]).as_int().unwrap()).unwrap();
        let d = &get(&reply, &["diagnostics"]).as_arr().unwrap()[i];
        assert!(get(check, &["check"]).as_str().unwrap().starts_with(get(d, &["decl"]).as_str().unwrap()));
    }
}

/// Written says that the text is changed; whether the program is green stands beside it, in the first line.
#[test]
fn what_is_written_and_red_says_both_at_once() {
    let todo = Todo::new("red");
    let edit = |args: &[&str]| {
        let all = [&["edit", todo.0.to_str().unwrap(), "--no-cache", "--runs", "5", "--traces", "5"], args].concat();
        let out = Command::new(env!("CARGO_BIN_EXE_spec-lang")).args(all).output().unwrap();
        let text = String::from_utf8(out.stdout).unwrap();
        (out.status.code().unwrap(), text.lines().next().unwrap().to_string())
    };
    let wrong = ["--replace", "board.next_no", "--with", "state next_no: Int where self > 0 = 5;"];
    let (code, first) = edit(&[&wrong[..], &["--dry-run"]].concat());
    assert!(code == 1 && first.starts_with("not written, and red: "), "{code} {first}");
    let (code, first) = edit(&wrong);
    assert!(code == 1 && first.starts_with("written, and red: ") && first.ends_with(" not green"), "{code} {first}");
    let right = ["--replace", "board.next_no", "--with", "state next_no: Int where self > 0 = 1;"];
    assert_eq!(edit(&right), (0, "written".to_string()));
}

/// Several edits, the last of which cannot be made; a text that is not in the grammar; a program that does not check;
/// a trial. None of them touches a byte.
#[test]
fn what_is_refused_leaves_every_byte_as_it_was() {
    let todo = Todo::new("refused");
    let before = todo.files();
    let rename = r#"{"op":"rename","target":"board.tasks","to":"items"}"#;
    let cases: [(String, &str, &str); 6] = [
        (format!(r#"{{"edits":[{rename},{{"op":"remove","target":"board.gone"}}]}}"#), "E-EDIT", "edit"),
        (r#"{"edits":[{"op":"add","target":"board.add","with":"let = 1;"}]}"#.into(), "E-PARSE", "edit"),
        (r#"{"edits":[{"op":"remove","target":"board.tasks"}]}"#.into(), "E-NAME-UNKNOWN", "check"),
        (r#"{"edits":[{"op":"remove","target":"board.add","at":"@uses"}]}"#.into(), "E-EFFECT-UNDECLARED", "check"),
        (r#"{"edits":[{"op":"remove","target":"board.add","base":"w:000000"}]}"#.into(), "E-STALE", "edit"),
        (
            r#"{"edits":[{"op":"renamed","target":"board.put","to":"board.add"}],"reads":{"board.add":"w:000000"}}"#
                .into(),
            "E-STALE",
            "edit",
        ),
    ];
    for (request, want, stage) in &cases {
        let (reply, code) = todo.edit(&["-"], request);
        assert_eq!((code, get(&reply, &["ok"])), (1, &Json::from(false)), "{request}");
        assert_eq!(get(&reply, &["result", "written"]), &Json::from(false), "{request}");
        assert!(codes(&reply).contains(want), "{request}: {reply}");
        let at = get(&reply, &["result"]).get("stage").and_then(Json::as_str);
        assert_eq!(at, Some(*stage).filter(|s| *s != "edit"), "{request}");
        assert_eq!(todo.files(), before, "{request}");
    }
    let (reply, code) = todo.edit(&["-", "--dry-run"], &format!(r#"{{"edits":[{rename}]}}"#));
    assert_eq!((code, get(&reply, &["result", "written"])), (0, &Json::from(false)));
    assert_eq!(todo.files(), before, "a trial");
}

/// What a reader holds of the program is a handle; an edit with it is refused as soon as the text is another one.
#[test]
fn the_handle_that_view_shows_is_the_base_of_an_edit() {
    let todo = Todo::new("base");
    let out = Command::new(env!("CARGO_BIN_EXE_spec-lang"))
        .args(["view", todo.0.to_str().unwrap(), "board.done", "--json"])
        .output()
        .unwrap();
    let card = Json::parse(&String::from_utf8(out.stdout).unwrap()).unwrap();
    let handle = get(&card, &["result", "handle"]).as_str().unwrap();
    let edit = |with: &str| todo.edit(&["--replace", "board.done", "--base", handle, "--with", with], "");
    assert_eq!(edit("@why(\"a task is done once\")").1, 0);
    let (reply, code) = edit("@why(\"twice\")");
    assert_eq!((code, codes(&reply)), (1, vec!["E-STALE"]));
    let now = &get(&reply, &["result", "current"]).as_arr().unwrap()[0];
    assert!(get(now, &["text"]).as_str().unwrap().contains("a task is done once"), "{now}");
}
