//! `test --watch`: a run for every state of the files that somebody leaves behind, however they are written.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_wire::Json;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::thread::sleep;
use std::time::Duration;

/// How long a run may take on a machine that is busy with others.
const PATIENCE: Duration = Duration::from_secs(120);

/// A folder of its own: `libs/`, a cache and the program in `src/`.
struct Place(PathBuf);

impl Place {
    fn new(name: &str) -> Place {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("watch").join(name);
        if dir.exists() {
            fs::remove_dir_all(&dir).unwrap();
        }
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::create_dir_all(dir.join("libs")).unwrap();
        Place(dir)
    }

    /// Whole at once, as many editors save: another file takes the place of the old one.
    fn put(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(self.0.join("new"), text).unwrap();
        fs::rename(self.0.join("new"), path).unwrap();
    }

    fn watch(&self, args: &[&str]) -> Watched {
        let mut test = Command::new(env!("CARGO_BIN_EXE_spec-lang"));
        test.args(["test", "src", "--watch"])
            .args(args)
            .current_dir(&self.0)
            .env("SPEC_LANG_CACHE", self.0.join("cache"));
        let mut child = test.stdout(Stdio::piped()).spawn().unwrap();
        let lines = BufReader::new(child.stdout.take().unwrap()).lines().map_while(Result::ok);
        let (say, said) = channel();
        std::thread::spawn(move || lines.for_each(|line| drop(say.send(line))));
        Watched { child, said }
    }
}

struct Watched {
    child: Child,
    said: Receiver<String>,
}

impl Watched {
    fn line(&self) -> String {
        self.said.recv_timeout(PATIENCE).unwrap()
    }

    fn json(&self) -> Json {
        let line = self.line();
        Json::parse(&line).unwrap_or_else(|e| panic!("{e:?}: {line}"))
    }

    /// The next reply that says so: what somebody reads while a file is written may be one more.
    fn until(&self, ok: bool) -> Json {
        loop {
            let reply = self.json();
            if reply.get("ok").and_then(Json::as_bool) == Some(ok) {
                return reply;
            }
        }
    }

    /// The lines of a run, as text.
    fn run(&self) -> Vec<String> {
        let mut lines = vec![self.line()];
        assert!(lines[0].starts_with("run "), "{lines:?}");
        while !["checks: ", "check: ", " error"].iter().any(|end| lines[lines.len() - 1].contains(end)) {
            lines.push(self.line());
        }
        lines
    }

    fn says_nothing(&self) {
        let said = self.said.recv_timeout(Duration::from_millis(600));
        assert!(said.is_err(), "{said:?}");
    }
}

impl Drop for Watched {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// So many traces take longer than anybody waits here.
#[test]
fn a_save_ends_the_run_before_it() {
    let place = Place::new("ends");
    let long = "state n: Int = 0;\nrule up() = { n = n + 1; }\nlaw some(t: Trace[up]) = t.states.all(w => w.n >= 0);\n";
    place.put("src/main.slg", long);
    let watched = place.watch(&["--json", "--stream", "--traces", "100000000"]);
    let event = |line: &Json| line.get("event").and_then(Json::as_str).map(str::to_string);
    assert_eq!(event(&watched.json()).as_deref(), Some("run"));
    place.put("src/main.slg", GREEN);
    let next = watched.json();
    assert_eq!((event(&next).as_deref(), next.get("number")), (Some("run"), Some(&Json::Int(2))), "{next}");
    watched.until(true);
}

const RED: &str = "test a = { assert 1 == 2; }\n";
const GREEN: &str = "test a = { assert 1 + 1 == 2; }\n";

#[test]
fn a_reply_a_line_for_every_change() {
    let place = Place::new("json");
    place.put("src/main.slg", GREEN);
    let watched = place.watch(&["--json"]);
    let ok = |reply: &Json| reply.get("ok").and_then(Json::as_bool);
    assert_eq!(ok(&watched.json()), Some(true));
    place.put("src/main.slg", RED);
    assert_eq!(ok(&watched.json()), Some(false));
    place.put("src/main.slg", "test a = ");
    let stage = watched.json().get("result").and_then(|r| r.get("stage")?.as_str().map(str::to_string));
    assert_eq!(stage.as_deref(), Some("parse"));
    place.put("src/main.slg", GREEN);
    assert_eq!(ok(&watched.json()), Some(true));
}

/// For whoever looks on: what changed, what is not green, and how many are; no line has an escape in it.
#[test]
fn a_log_has_what_is_not_green() {
    let place = Place::new("text");
    place.put("src/main.slg", &format!("{RED}test b = {{ assert 1 + 1 == 2; }}\n"));
    let watched = place.watch(&[]);
    let first = watched.run();
    assert_eq!((first[0].as_str(), first[1].as_str()), ("run 1", "  main"), "{first:?}");
    assert!(first[2].starts_with("    FAIL    test     a"), "{first:?}");
    let said = first.join("\n");
    assert!(
        !said.contains("pass  ") && said.contains("2 checks: 1 passed, 1 failed") && !said.contains('\x1b'),
        "{said}"
    );
    place.put("src/main.slg", &format!("{GREEN}test b = {{ assert 1 + 1 == 2; }}\n"));
    let second = watched.run();
    // Green for the first time after red: what green does not say, before the count that ends every run.
    let asks = "what would these checks not notice? `spec-lang test --mutate`";
    assert_eq!((second.len(), second[0].as_str(), second[1].as_str()), (3, "run 2 (main.slg)", asks), "{second:?}");
    assert!(second[2].starts_with("2 checks: 2 passed"), "{second:?}");
    // Broken in two places at once.
    place.put("src/main.slg", "test a = \n");
    let third = watched.run();
    assert_eq!((third[0].as_str(), third.last().unwrap().as_str()), ("run 3 (main.slg)", "1 error"), "{third:?}");
    place.put("src/main.slg", RED);
    assert_eq!(watched.run()[0], "run 4 (main.slg)");
    place.put("src/main.slg", GREEN);
    let fifth = watched.run();
    assert_eq!((fifth.len(), fifth[0].as_str()), (2, "run 5 (main.slg)"), "it is said once: {fifth:?}");
}

#[test]
fn a_log_says_why_a_denied_warning_is_red() {
    let place = Place::new("denied");
    place.put("src/main.slg", "test a = { let x = 2; assert 1 + 1 == 2; }\n");
    let said = place.watch(&["--deny", "warnings"]).run();
    let last = said.last().unwrap();
    let why = "1 warning; red: 1 warning is denied (--deny warnings): W-LINT-UNUSED-LOCAL";
    assert!(last.contains("1 passed, 0 failed") && last.ends_with(why), "{said:?}");
}

#[test]
fn a_stream_says_when_a_run_begins_and_each_check() {
    let place = Place::new("stream");
    place.put("src/main.slg", RED);
    let watched = place.watch(&["--json", "--stream"]);
    let event = |j: &Json| j.get("event").and_then(Json::as_str).map(str::to_string);
    let run = || {
        let (began, check, reply) = (watched.json(), watched.json(), watched.json());
        assert_eq!((event(&check).as_deref(), event(&reply)), (Some("check"), None));
        assert_eq!(reply.get("verb").and_then(Json::as_str), Some("test"));
        (began.to_string(), check.get("status").and_then(Json::as_str).unwrap().to_string())
    };
    assert_eq!(run(), (r#"{"event":"run","number":1,"changed":[]}"#.into(), "fail".into()));
    place.put("src/main.slg", GREEN);
    assert_eq!(run(), (r#"{"event":"run","number":2,"changed":["main.slg"]}"#.into(), "pass".into()));
}

#[test]
fn a_file_that_is_written_piece_by_piece_is_read_whole_in_the_end() {
    let place = Place::new("pieces");
    place.put("src/main.slg", RED);
    let watched = place.watch(&["--json"]);
    watched.until(false);
    let mut file = fs::File::create(place.0.join("src/main.slg")).unwrap();
    for piece in ["test a = { as", "sert 1 == ", "1; }\n"] {
        sleep(Duration::from_millis(120));
        file.write_all(piece.as_bytes()).unwrap();
        file.flush().unwrap();
    }
    watched.until(true);
}

#[test]
fn files_and_folders_that_come_and_go() {
    let place = Place::new("folders");
    place.put("src/main.slg", GREEN);
    let watched = place.watch(&["--json"]);
    watched.until(true);
    // A folder that was not there, and a file in it later.
    fs::create_dir_all(place.0.join("src/shop/deep")).unwrap();
    sleep(Duration::from_millis(100));
    place.put("src/shop/deep/stock.slg", RED);
    watched.until(false);
    place.put("src/shop/deep/stock.slg", GREEN);
    watched.until(true);
    // Another folder in its place, and then a file of that one.
    place.put("other/deep/stock.slg", RED);
    fs::rename(place.0.join("src/shop"), place.0.join("old")).unwrap();
    fs::rename(place.0.join("other"), place.0.join("src/shop")).unwrap();
    watched.until(false);
    place.put("src/shop/deep/stock.slg", GREEN);
    watched.until(true);
    // The whole project is another one.
    place.put("next/main.slg", RED);
    fs::rename(place.0.join("src"), place.0.join("before")).unwrap();
    fs::rename(place.0.join("next"), place.0.join("src")).unwrap();
    watched.until(false);
    place.put("src/main.slg", GREEN);
    watched.until(true);
}

#[test]
fn a_program_that_is_not_there_yet() {
    let place = Place::new("later");
    fs::remove_dir(place.0.join("src")).unwrap();
    let watched = place.watch(&["--json"]);
    watched.until(false);
    place.put("src/main.slg", GREEN);
    watched.until(true);
}

#[test]
fn a_library_that_changes() {
    let place = Place::new("library");
    let two = |n: u32| format!("pub fn two() -> Int = {n};\n");
    place.put("src/main.slg", "use pair;\ntest a = { assert pair.two() == 2; }\n");
    let watched = place.watch(&["--json"]);
    watched.until(false);
    place.put("libs/pair/contract.slg", &two(3));
    place.put("libs/pair/contract.slg", &two(2));
    watched.until(true);
    place.put("libs/pair/contract.slg", &two(3));
    watched.until(false);
}

#[test]
fn what_says_the_same_is_no_change() {
    let place = Place::new("same");
    place.put("src/main.slg", GREEN);
    let watched = place.watch(&[]);
    watched.run();
    place.put("src/main.slg", GREEN);
    place.put("src/notes.txt", "nothing of the program");
    place.put("src/.main.slg", RED);
    place.put("src/out/main.slg", RED);
    watched.says_nothing();
    place.put("src/main.slg", RED);
    assert_eq!(watched.run()[0], "run 2 (main.slg)");
}
