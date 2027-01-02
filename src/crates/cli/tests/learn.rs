//! `docs/learn/`: every lesson does what it says it does.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "support/files.rs"]
mod files;

use spec_lang_verbs::explain::{LESSONS, explain};
use spec_lang_wire::Json;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

fn run(dir: &Path, args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_spec-lang")).args(args).current_dir(dir).output().unwrap();
    (out.status.code().unwrap(), String::from_utf8([out.stdout, out.stderr].concat()).unwrap())
}

fn empty(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("learn-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// `//~ CODE` at the end of a line, by the line's number.
fn marks(text: &str) -> BTreeSet<(i128, String)> {
    let marked = (1..).zip(text.lines()).filter_map(|(i, line)| Some((i, line.rsplit_once("//~ ")?.1)));
    marked.map(|(i, code)| (i, code.to_string())).collect()
}

fn found(report: &str) -> BTreeSet<(i128, String)> {
    let reply = Json::parse(report).unwrap();
    let place = |d: &Json| {
        let line = d.get("span")?.get("start")?.get("line")?.as_int()?;
        Some((line, d.get("code")?.as_str()?.to_string()))
    };
    reply.get("diagnostics").unwrap().as_arr().unwrap().iter().map(|d| place(d).unwrap()).collect()
}

#[test]
fn every_lesson_runs_and_only_what_it_marks_is_red() {
    let dir = files::repo("docs/learn");
    let on_disk: BTreeSet<String> =
        files::walk(&dir, "slg").iter().map(|f| f.file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(on_disk, LESSONS.iter().map(|(file, _)| file.to_string()).collect());
    let mut red = 0;
    for (n, (file, text)) in (1..).zip(LESSONS) {
        assert!(text.starts_with(&format!("// {n}. ")), "{file} is lesson {n}");
        let marks = marks(text);
        red += marks.len();
        let (code, report) = run(&dir, &["test", file, "--json", "--no-cache", "--deny", "warnings"]);
        assert_eq!((code == 0, found(&report)), (marks.is_empty(), marks), "{file}: {report}");
        let (code, said) = run(&dir, &["fmt", "--check", file]);
        assert_eq!(code, 0, "{file}: {said}");
    }
    assert_eq!(red, 2, "a test for every value, and a law, find something");
}

/// What lesson 9 is there for: two people at a counter, and one card.
#[test]
fn the_law_finds_the_card_joined_to_itself() {
    let (_, report) = run(&files::repo("docs/learn"), &["test", "two_cards.slg", "--json", "--no-cache"]);
    let reply = Json::parse(&report).unwrap();
    let trace = reply.get("diagnostics").unwrap().as_arr().unwrap()[0].get("counterexample").unwrap().get("trace");
    let last = trace.unwrap().as_arr().unwrap().last().unwrap().as_str().unwrap().to_string();
    let who = ["Ana", "Bob", "Cleo"].into_iter().find(|who| last.contains(&format!("join({who}, to: {who})")));
    assert!(who.is_some(), "{last}");
}

/// A lesson is had with the command alone, and the last one is software.
#[test]
fn a_lesson_is_written_run_and_built() {
    let dir = empty("written");
    let (code, said) = run(&dir, &["explain", "10", "--write"]);
    assert_eq!((code, said.lines().next()), (0, Some("counter.slg")));
    assert_eq!(run(&dir, &["explain", "10", "--write"]).0, 1, "a file that is there stays");
    assert_eq!(run(&dir, &["test", "counter.slg", "--no-cache"]).0, 0);
    for target in ["ts", "ruby", "rust", "cpp"] {
        let file = format!("{target}.slg");
        std::fs::write(dir.join(&file), LESSONS[9].1.replace("@target(ts)", &format!("@target({target})"))).unwrap();
        let (code, said) = run(&dir, &["build", &file, "--out", target]);
        assert_eq!(code, 0, "{said}");
        assert!(dir.join(target).join("StampCard/bin/build").is_file(), "{said}");
    }
}

/// Where the lessons end the README names words to ask for: each has a page, and what is said of `prove` is true.
#[test]
fn what_comes_after_the_ten_can_be_asked_for() {
    let readme = std::fs::read_to_string(files::repo("docs/learn/README.md")).unwrap();
    let after = readme.split_once("\n## After the ten\n").unwrap().1.split_once("\nThen: ").unwrap().0;
    let asked: Vec<&str> =
        after.lines().filter(|l| l.contains("explain ")).flat_map(|l| l.split('`').skip(1).step_by(2)).collect();
    let topics: Vec<&str> = asked.iter().map(|a| a.trim_start_matches("spec-lang explain ")).collect();
    assert!(topics.len() > 15, "{topics:?}");
    for topic in topics.into_iter().filter(|t| !["errors", "spec-lang prove"].contains(t)) {
        let page = explain(Some(topic), Path::new(".")).unwrap_or_else(|why| panic!("{why}"));
        assert!(!page.programs.is_empty(), "{topic}");
    }
    let dir = empty("proven");
    std::fs::write(dir.join("rest.slg"), &explain(Some("proven"), &dir).unwrap().programs[0].source).unwrap();
    let (code, tested) = run(&dir, &["test", ".", "--no-cache"]);
    assert!(code == 0 && tested.contains("sampled(100)"), "{tested}");
    let (code, proved) = run(&dir, &["prove"]);
    assert!(code == 0 && proved.contains("2 claims: 2 proven, which hold for every input"), "{proved}");
}
