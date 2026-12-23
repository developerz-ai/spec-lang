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

/// The command lines of the guide, the `|` of its tables apart.
fn commands(guide: &str) -> Vec<Vec<String>> {
    let lines = guide.split('`').filter(|c| c.starts_with("spec-lang ") && !c.contains('<') && !c.ends_with(".lock"));
    lines.map(|line| line.split_whitespace().skip(1).map(str::to_string).collect()).collect()
}

/// The program is green without a warning, and each command of the guide does something on it.
#[test]
fn a_new_project_is_green_and_its_guide_is_true() {
    let dir = empty("new");
    let (code, said) = run(&dir, &["init", "game"]);
    assert_eq!(code, 0, "{said}");
    let files: Vec<&str> = said.lines().map_while(|l| l.split_whitespace().next()).collect();
    assert_eq!(files, ["game/cards.slg", "game/AGENTS.md", "game/.gitignore", "game/spec-lang.lock"]);
    assert!(said.contains("\n  cd game\n") && !said.contains("spec-lang build"), "{said}");
    let game = dir.join("game");
    let (code, report) = run(&game, &["test", "--no-cache", "--deny", "warnings"]);
    assert_eq!(code, 0, "{report}");
    assert_eq!(run(&game, &["fmt", "--check", "."]).0, 0);
    let mut commands = commands(&read(&game, "AGENTS.md"));
    // After it the others would speak of another name.
    commands.sort_by_key(|c| c.contains(&"--rename".to_string()));
    assert_eq!(commands.len(), 9, "{commands:?}");
    for command in commands.iter().filter(|c| c[0] != "mcp") {
        let args: Vec<&str> = command.iter().map(String::as_str).collect();
        // `build` has no app to print yet.
        let (code, said) = run(&game, &args);
        assert_eq!(code, i32::from(args == ["build"]), "{command:?}: {said}");
    }
    assert!(read(&game, "cards.slg").contains("rule merge("));
}

/// What `init` tells to try: only the law sees that the guard is gone.
#[test]
fn a_planted_mistake_is_found_by_the_law_alone() {
    let dir = empty("mistake");
    let (_, said) = run(&dir, &["init"]);
    let guard = said.split('`').find(|quoted| quoted.starts_with("@guard")).unwrap();
    let text = read(&dir, "cards.slg");
    assert_eq!(text.matches(guard).count(), 1, "{guard}");
    std::fs::write(dir.join("cards.slg"), text.replace(&format!("{guard}\n"), "")).unwrap();
    let (code, report) = run(&dir, &["test", "--no-cache"]);
    assert_eq!(code, 1, "{report}");
    assert!(report.contains("pass    test") && report.contains("FAIL    law"), "{report}");
    assert!(report.contains("2 checks: 1 passed, 1 failed"), "{report}");
}

/// In each language, called after its directory.
#[test]
fn an_app_is_checked_and_printed() {
    for target in ["ts", "rust", "ruby", "cpp"] {
        let dir = empty(&format!("app-{target}"));
        let (code, said) = run(&dir, &["init", "my shop", "--app", "cli", "--target", target]);
        assert_eq!(code, 0, "{said}");
        let shop = dir.join("my shop");
        assert!(read(&shop, "app.slg").contains(&format!("@target({target})\n@bin(\"my-shop\")")));
        let (code, report) = run(&shop, &["test", "--no-cache", "--deny", "warnings"]);
        assert_eq!(code, 0, "{report}");
        assert_eq!(run(&shop, &["fmt", "--check", "."]).0, 0);
        let (code, report) = run(&shop, &["build"]);
        assert_eq!(code, 0, "{report}");
        assert!(shop.join("out/MyShop/bin/build").is_file(), "{report}");
        assert!(report.contains("start it: ./out/MyShop/bin/build && ./out/MyShop/"), "{report}");
    }
}

#[test]
fn a_project_is_made_once() {
    let dir = empty("twice");
    assert_eq!(run(&dir, &["init"]).0, 0);
    std::fs::write(dir.join("cards.slg"), "fn mine() -> Int = 1;\n").unwrap();
    let (code, why) = run(&dir, &["init"]);
    let said = "error: . is a project already: it has a spec-lang.lock. `spec-lang test` runs what is there, `spec-lang \
                view` lists it\n";
    assert_eq!((code, why.as_str()), (1, said));
    assert_eq!(read(&dir, "cards.slg"), "fn mine() -> Int = 1;\n");
}

/// The guide speaks of the program that is there, and what was written by hand is kept and said to be.
#[test]
fn what_is_there_stays() {
    let dir = empty("there");
    std::fs::create_dir(dir.join("shop")).unwrap();
    std::fs::write(dir.join("shop/stock.slg"), "fn two() -> Int = 2;\n").unwrap();
    std::fs::write(dir.join(".gitignore"), "node_modules/").unwrap();
    let (code, said) = run(&dir, &["init"]);
    assert_eq!(code, 0, "{said}");
    assert!(said.lines().any(|l| l.starts_with("./.gitignore") && l.contains("kept as it is")), "{said}");
    assert!(!dir.join("cards.slg").exists() && !said.contains("@guard"), "it has a program");
    assert_eq!(read(&dir, ".gitignore"), "node_modules/\nout/\n");
    let guide = read(&dir, "AGENTS.md");
    assert!(guide.contains("spec-lang edit --rename shop.stock.two --to two_again"), "{guide}");
    assert_eq!(run(&dir, &["view", "shop.stock.two"]).0, 0);
    assert_eq!(run(&dir, &["test"]).0, 0);
}

#[test]
fn an_app_needs_the_example() {
    let dir = empty("needs");
    std::fs::write(dir.join("stock.slg"), "fn two() -> Int = 2;\n").unwrap();
    let (code, why) = run(&dir, &["init", "--app", "cli"]);
    assert_eq!((code, why.as_str()), (1, "error: . has a program, and an app is of its rules: write one\n"));
    assert!(!dir.join("spec-lang.lock").exists());
    assert!(
        run(&dir, &["init", "x", "--app", "cli", "--target", "java"]).1.contains("one of rust, ts, bun, ruby, cpp")
    );
    assert_eq!(run(&dir, &["init", "x", "--target", "ts"]).0, 2);
}
