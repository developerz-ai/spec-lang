//! `spec-lang init`: what is new is green, and nothing that was there is lost.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::process::Command;

/// Exit code and both outputs of `spec-lang <args>` in `dir`.
fn run(dir: &Path, args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_spec-lang")).args(args).current_dir(dir).output().unwrap();
    let text = [out.stdout, out.stderr].concat();
    (out.status.code().unwrap(), String::from_utf8(text).unwrap())
}

fn empty(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("init-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn read(dir: &Path, name: &str) -> String {
    std::fs::read_to_string(dir.join(name)).unwrap()
}

/// The program is green without a warning, and each command of the guide does something on it.
#[test]
fn a_new_project_is_green_and_its_guide_is_true() {
    let dir = empty("new");
    let files = "game/level.slg\ngame/AGENTS.md\ngame/.gitignore\ngame/spec-lang.lock\n";
    assert_eq!(run(&dir, &["init", "game"]), (0, files.into()));
    let game = dir.join("game");
    let (code, report) = run(&game, &["test", "--no-cache", "--deny", "warnings"]);
    assert_eq!(code, 0, "{report}");
    assert_eq!(run(&game, &["fmt", "--check", "level.slg"]).0, 0);
    let guide = read(&game, "AGENTS.md");
    let commands: Vec<&str> =
        guide.split('`').filter(|c| c.starts_with("spec-lang ") && c.contains("level.")).collect();
    assert_eq!(commands.len(), 3, "{guide}");
    for command in commands {
        let words = command.split('\'').enumerate();
        let args: Vec<&str> = words
            .flat_map(|(i, part)| if i % 2 == 1 { vec![part] } else { part.split_whitespace().collect() })
            .collect();
        let (code, said) = run(&game, &args[1..]);
        assert_eq!(code, 0, "{command}: {said}");
    }
    assert!(read(&game, "level.slg").contains("rule raise()"));
}

#[test]
fn a_project_is_made_once() {
    let dir = empty("twice");
    assert_eq!(run(&dir, &["init"]).0, 0);
    std::fs::write(dir.join("level.slg"), "fn mine() -> Int = 1;\n").unwrap();
    let (code, why) = run(&dir, &["init"]);
    assert_eq!((code, why.as_str()), (1, "error: . is a project already: it has a spec-lang.lock\n"));
    assert_eq!(read(&dir, "level.slg"), "fn mine() -> Int = 1;\n");
}

#[test]
fn what_is_there_stays() {
    let dir = empty("there");
    std::fs::create_dir(dir.join("shop")).unwrap();
    std::fs::write(dir.join("shop/stock.slg"), "fn two() -> Int = 2;\n").unwrap();
    std::fs::write(dir.join("AGENTS.md"), "ours").unwrap();
    std::fs::write(dir.join(".gitignore"), "node_modules/").unwrap();
    assert_eq!(run(&dir, &["init"]), (0, "./spec-lang.lock\n".into()));
    assert!(!dir.join("level.slg").exists(), "it has a program");
    assert_eq!((read(&dir, "AGENTS.md"), read(&dir, ".gitignore")), ("ours".into(), "node_modules/\nout/\n".into()));
}
