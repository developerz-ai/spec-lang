//! A value with a label is said by nothing the toolchain writes: no report, reply, counterexample, story, table, proof,
//! difference or kept file. The programs of `hidden/` make such values when they run, so a text that has one of them has
//! it from a run and not from the source.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// A text with a label, and the first digits of a number with one: they are near it where a word does not take it.
const MARKS: [&str; 2] = ["zzqq", "6271056"];

fn marked(text: &str) -> bool {
    MARKS.iter().any(|mark| text.contains(mark))
}

/// A program in a directory of its own, and its cache.
struct Place(PathBuf);

impl Place {
    fn new(name: &str, source: &str) -> Place {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("hidden-{name}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::write(dir.join("src/main.slg"), source).unwrap();
        Place(dir)
    }

    /// All that the command says, on either channel, to these lines on its input.
    fn says(&self, args: &[&str], input: &str) -> String {
        let mut command = Command::new(env!("CARGO_BIN_EXE_spec-lang"));
        command.args(args).current_dir(&self.0).env("SPEC_LANG_CACHE", self.0.join("cache"));
        let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(matches!(out.status.code(), Some(0 | 1)), "{args:?}: {out:?}");
        [out.stdout, out.stderr].map(|bytes| String::from_utf8(bytes).unwrap()).concat()
    }

    /// The same, held against the marks. A text without a hole would say nothing of whether values are hidden.
    fn hides(&self, args: &[&str], input: &str) {
        let said = self.says(args, input);
        assert!(!marked(&said), "{args:?} says a value with a label:\n{said}");
        assert!(said.contains("?secret"), "{args:?} says no value with a label, hidden or not:\n{said}");
    }
}

/// Every file under `dir`.
fn files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    let paths = entries.map(|e| e.unwrap().path());
    paths.flat_map(|p| if p.is_dir() { files(&p) } else { vec![p] }).collect()
}

/// What each verb is asked of both programs.
fn verbs(place: &Place, looks: &str, only: &str) {
    let few = ["--runs", "10", "--traces", "10"];
    let test = |more: &[&str]| place.hides(&[&["test", "src"], more, &few].concat(), "");
    // The second run has what the first one kept.
    test(&[]);
    test(&["--json"]);
    // Where the handle of a counterexample would stand it says why there is none.
    let said = place.says(&["test", "src", "--no-mends"], "");
    assert!(said.contains("no --replay: it has a value that is not shown"), "{said}");
    test(&["--json", "--stream", "--digests", "--no-cache", "--no-mends"]);
    test(&["--mutate", only]);
    test(&["--coverage", "--no-mends"]);
    place.hides(&["story", "src", "main"], "");
    place.hides(&["story", "src", "main", "--json"], "");
    place.hides(&["story", "src", "main", "--markdown"], "");
    place.hides(&["run", "src", looks], "");
    place.hides(&["run", "src", looks, "--json"], "");
    place.hides(&["repl", "src"], &looks.replace("; ", "\n"));
    // The same program with other values in it.
    let old = place.0.join("old");
    fs::create_dir_all(&old).unwrap();
    let source = fs::read_to_string(place.0.join("src/main.slg")).unwrap();
    fs::write(old.join("main.slg"), source.replace("\"qq{n}\"", "\"qq{n + 1}\"")).unwrap();
    for form in
        [&[][..], &["--json"], &["--markdown"], &["--story"], &["--story", "--json"], &["--story", "--markdown"]]
    {
        place.hides(&[&["diff", "old", "src"], form, &few].concat(), "");
    }
    // The third time a model gets the same error it is told the run step by step.
    let call = |id: usize| {
        let test = r#"{"name":"test","arguments":{"session":"s","runs":10,"traces":10}}"#;
        format!(r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{test}}}"#)
    };
    let hello = r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}"#;
    let lines: Vec<String> = std::iter::once(hello.to_string()).chain((1..=4).map(call)).collect();
    place.hides(&["mcp", "src"], &format!("{}\n", lines.join("\n")));
    let kept = files(&place.0.join("cache"));
    assert!(!kept.is_empty(), "nothing was kept, so nothing was looked at");
    for file in kept {
        assert!(!marked(&String::from_utf8_lossy(&fs::read(&file).unwrap())), "{} has a value", file.display());
    }
}

const INSIDE: &str = include_str!("hidden/inside/main.slg");
const OUTSIDE: &str = include_str!("hidden/outside/main.slg");
const BY_DEFAULT: &str = include_str!("hidden/by_default/main.slg");

#[test]
fn no_verb_says_a_value_with_a_label() {
    let place = Place::new("inside", INSIDE);
    let looks = "fill(1); users; last; ways; codes; by_key; key_of(users[1]); mark(2); set(1, key: mark(1)); index(3)";
    verbs(&place, looks, "fill");
    place.hides(&["edges", "src", "set"], "");
    place.hides(&["edges", "src", "set", "--json"], "");
    place.hides(&["test", "src", "--find", "t.states.any(s => s.users.size > 1)", "--in", "main"], "");
    // It takes no time of a program with a red check, and names the check only.
    assert!(!marked(&place.says(&["bench", "src", "--runs", "10", "--traces", "10"], "")));
    place.hides(&["prove", "src", "--all"], "");
    place.hides(&["prove", "src", "--all", "--json"], "");
    place.hides(&["lir", "src", "--eval", "--json", "--runs", "10", "--traces", "10"], "");
}

#[test]
fn nor_one_that_went_out_and_came_back() {
    let place = Place::new("outside", OUTSIDE);
    verbs(&place, "store(1); row(1); tell(1); go(1); rows; heard; tasks.dead; vault.kept; vault.last", "row");
}

#[test]
fn nor_one_that_a_parameter_has_by_its_default() {
    let place = Place::new("by-default", BY_DEFAULT);
    verbs(&place, "held(2); by_hand(1); never(1); twice(1); tick()", "tick");
    place.hides(&["test", "src", "--find", "t.states.any(s => s.sum > 1)", "--in", "main"], "");
    place.hides(&["prove", "src", "--all"], "");
    place.hides(&["lir", "src", "--eval", "--json", "--runs", "10", "--traces", "10"], "");
}

/// Without their labels the same programs do say them, so the marks above are looked for in the right place.
#[test]
fn without_a_label_it_is_said() {
    let by_default = Place::new("plain-by-default", &BY_DEFAULT.replace("@secret", ""));
    assert!(marked(&by_default.says(&["test", "src", "--no-mends"], "")));
    for (name, source) in [("inside", INSIDE), ("outside", OUTSIDE)] {
        let plain = source.replace("@secret", "").replace("@pii", "");
        let place = Place::new(&format!("plain-{name}"), &plain);
        let said = place.says(&["test", "src", "--no-mends"], "");
        assert!(marked(&said), "{name}");
        // What is drawn repeats it, or comes near, in each of the ways that these are green to deny.
        for check in ["l_drawn", "l_near", "l_argument", "p_beside", "l_second"] {
            let is_red = |line: &str| line.trim_start().starts_with("FAIL") && line.contains(check);
            assert_eq!(said.lines().any(is_red), name == "inside", "{check} of {name}:\n{said}");
        }
        let kept = files(&place.0.join("cache"));
        // What went out of the program is in no counterexample.
        assert_eq!(kept.iter().any(|f| marked(&fs::read_to_string(f).unwrap())), name == "inside", "{name}");
    }
}

/// What a law is asked of may have a label on the way: neither the law nor the run that shows a mistake says a value.
#[test]
fn a_law_is_offered_without_what_is_hidden() {
    let source = "@secret
type Secret = Text;
type User(name: Text, @secret key: Text, tries: Int = 0);
state users: Map[1..=3, User];
fn mark(n: Int) -> Secret = [\"zz\", \"qq{n}\", \"{7919 * 7919}\"].join(\"\");
rule join(id: 1..=3, name: Text) = { if not (id in users) { users[id] = User(name, key: mark(id)); } }
rule fail_once(id: 1..=3) = { if id in users { users[id].tries = users[id].tries + 1; } }
";
    let place = Place::new("laws", source);
    let said = place.says(&["laws", "src"], "");
    assert!(said.contains("1. ") && !said.contains(".key =="), "{said}");
    place.hides(&["laws", "src"], "");
    place.hides(&["laws", "src", "--json"], "");
}
