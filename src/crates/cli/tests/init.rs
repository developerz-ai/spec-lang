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

#[test]
fn the_way_into_a_folder_with_a_space_in_its_name_can_be_copied() {
    let (code, said) = run(&empty("spaced"), &["init", "my game"]);
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("\n  cd 'my game'\n"), "{said}");
}

/// The program is green without a warning, and each command of the guide does something on it.
#[test]
fn a_new_project_is_green_and_its_guide_is_true() {
    let dir = empty("new");
    let (code, said) = run(&dir, &["init", "game"]);
    assert_eq!(code, 0, "{said}");
    let files: Vec<&str> = said.lines().map_while(|l| l.split_whitespace().next()).collect();
    let source = ["game/cards.slg", "game/AGENTS.md"];
    let servers = ["game/.mcp.json", "game/.cursor/mcp.json", "game/.codex/config.toml", "game/.gemini/settings.json"];
    assert_eq!(files, [&source[..], &servers[..], &["game/.gitignore", "game/spec-lang.lock"]].concat());
    assert!(said.contains("\n  cd game\n") && !said.contains("spec-lang build"), "{said}");
    let game = dir.join("game");
    let (code, report) = run(&game, &["test", "--no-cache", "--deny", "warnings"]);
    assert_eq!(code, 0, "{report}");
    assert!(report.lines().last().unwrap().starts_with("2 checks: 2 passed, 0 failed"), "{report}");
    assert_eq!(run(&game, &["fmt", "--check", "."]).0, 0);
    let mut commands = commands(&read(&game, "AGENTS.md"));
    // After it the others would speak of another name.
    commands.sort_by_key(|c| c.contains(&"--rename".to_string()));
    assert_eq!(commands.len(), 12, "{commands:?}");
    for command in commands.iter().filter(|c| c[0] != "mcp") {
        let args: Vec<&str> = command.iter().map(String::as_str).collect();
        // `build` has no app to print yet.
        let (code, said) = run(&game, &args);
        assert_eq!(code, i32::from(args == ["build"]), "{command:?}: {said}");
    }
    assert!(read(&game, "cards.slg").contains("rule merge("));
}

/// What `init` tells to try, whatever is drawn: the first run is green and has nothing to say against the laws, and only the
/// law sees that the guard is gone.
#[test]
fn a_planted_mistake_is_found_by_the_law_alone() {
    let dir = empty("mistake");
    let (_, said) = run(&dir, &["init", "--app", "cli"]);
    let guard = said.split('`').find(|quoted| quoted.starts_with("@guard")).unwrap();
    let text = read(&dir, "cards.slg");
    assert_eq!(text.matches(guard).count(), 1, "{guard}");
    let seeds: Vec<String> = (0..10).map(|seed: u8| seed.to_string()).collect();
    for seed in &seeds {
        let (code, report) = run(&dir, &["test", "--no-cache", "--seed", seed]);
        assert_eq!(code, 0, "seed {seed}: {report}");
        assert!(report.lines().last().unwrap().starts_with("4 checks: 4 passed, 0 failed"), "seed {seed}: {report}");
    }
    std::fs::write(dir.join("cards.slg"), text.replace(&format!("{guard}\n"), "")).unwrap();
    for seed in &seeds {
        let (code, report) = run(&dir, &["test", "--no-cache", "--no-mends", "--seed", seed]);
        assert_eq!(code, 1, "seed {seed}: {report}");
        assert!(report.contains("pass    test") && report.contains("FAIL    law"), "seed {seed}: {report}");
        assert!(report.contains("4 checks: 3 passed, 1 failed"), "seed {seed}: {report}");
    }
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
        assert!(report.lines().last().unwrap().starts_with("4 checks: 4 passed, 0 failed"), "{report}");
        assert_eq!(run(&shop, &["fmt", "--check", "."]).0, 0);
        let (code, report) = run(&shop, &["build"]);
        assert_eq!(code, 0, "{report}");
        assert!(shop.join("out/MyShop/bin/build").is_file(), "{report}");
        assert!(report.contains(": ./out/MyShop/bin/build && ./out/MyShop/"), "{report}");
        assert!(!report.contains("forgets"), "{report}");
    }
}

/// Printing C++ takes a formatter, so `doctor` names it before `build` does, and both say how to get it.
#[test]
fn a_machine_without_clang_format_is_told_how_to_get_it() {
    let dir = empty("no-formatter");
    assert_eq!(run(&dir, &["init", "--app", "cli", "--target", "cpp"]).0, 0);
    for command in ["doctor", "build"] {
        let mut bare = Command::new(env!("CARGO_BIN_EXE_spec-lang"));
        let out = bare.arg(command).current_dir(&dir).env("PATH", "").output().unwrap();
        let said = String::from_utf8([out.stdout, out.stderr].concat()).unwrap();
        assert_eq!(out.status.code(), Some(1), "{said}");
        let line = said.lines().find(|line| line.contains("clang-format")).unwrap_or_default();
        assert!(line.contains("not found") && line.contains("`uv tool install clang-format`"), "{command}: {said}");
    }
}

/// The first thing that somebody asks who has just installed it, in whatever folder: nothing is wrong there.
#[test]
fn doctor_finds_no_errors_where_there_is_no_program() {
    let dir = empty("doctor-alone");
    let (code, said) = run(&dir, &["doctor"]);
    assert_eq!(code, 0, "{said}");
    assert!(said.ends_with("\nThere is no program here: `spec-lang init` begins one\n"), "{said}");
    assert!(!said.contains("error"), "{said}");
    std::fs::write(dir.join("cards.slg"), "fn mine() -> Int = yours;\n").unwrap();
    let (code, said) = run(&dir, &["doctor"]);
    assert_eq!(code, 1, "{said}");
    assert!(said.contains("The program here has errors") && said.contains("E-NAME-UNKNOWN"), "{said}");
}

/// Given again it adds what the project lacks, and takes nothing back.
#[test]
fn a_project_gets_what_it_lacks() {
    let dir = empty("twice");
    std::fs::create_dir(dir.join(".git")).unwrap();
    assert_eq!(run(&dir, &["init"]).0, 0);
    std::fs::write(dir.join("cards.slg"), "fn mine() -> Int = 1;\n").unwrap();
    std::fs::write(dir.join(".mcp.json"), "{}\n").unwrap();
    std::fs::remove_file(dir.join("AGENTS.md")).unwrap();
    let (code, said) = run(&dir, &["init", "--ci", "github"]);
    assert_eq!(code, 0, "{said}");
    let new: Vec<&str> = said.lines().take_while(|l| !l.is_empty() && !l.contains("kept as it is")).collect();
    assert_eq!(new.len(), 2, "{said}");
    assert!(new[0].starts_with("./AGENTS.md") && new[1].starts_with("./.github/workflows/spec-lang.yml"), "{said}");
    assert!(!said.contains("cards.slg"), "{said}");
    assert_eq!(
        (read(&dir, "cards.slg").as_str(), read(&dir, ".mcp.json").as_str()),
        ("fn mine() -> Int = 1;\n", "{}\n")
    );
}

/// GitHub reads workflows at the root of a repository alone.
#[test]
fn the_workflow_is_of_the_repository() {
    let dir = empty("ci");
    std::fs::create_dir(dir.join(".git")).unwrap();
    assert_eq!(run(&dir, &["init", "rules/shop", "--ci", "github"]).0, 0);
    let workflow = read(&dir, ".github/workflows/spec-lang.yml");
    assert!(workflow.contains("\n        working-directory: \"rules/shop\"\n"), "{workflow}");
    assert!(workflow.contains(&format!("/.github/actions/setup@v{}\n", env!("CARGO_PKG_VERSION"))), "{workflow}");
    for line in workflow.lines().filter_map(|l| l.split_once("run: spec-lang ")) {
        let args: Vec<&str> = line.1.split(' ').collect();
        let (code, said) = run(&dir.join("rules/shop"), &args);
        assert_eq!(code, 0, "{args:?}: {said}");
    }
    let alone = empty("ci-root");
    std::fs::create_dir(alone.join(".git")).unwrap();
    assert_eq!(run(&alone, &["init", "--ci", "github"]).0, 0);
    let workflow = read(&alone, ".github/workflows/spec-lang.yml");
    assert!(!workflow.contains("working-directory") && !workflow.contains("# {"), "{workflow}");
    let (code, why) = run(&alone, &["init", "--ci", "jenkins"]);
    assert_eq!((code, why.contains("one of github")), (2, true), "{why}");
}

/// What the files of the agents start is there and answers.
#[test]
fn an_agent_can_start_what_it_is_told_to() {
    let dir = empty("agents");
    assert_eq!(run(&dir, &["init"]).0, 0);
    for file in [".mcp.json", ".cursor/mcp.json", ".gemini/settings.json"] {
        let text = read(&dir, file);
        assert!(text.contains("\"command\": \"spec-lang\"") && text.contains("[\"mcp\""), "{file}: {text}");
    }
    assert!(read(&dir, ".codex/config.toml").starts_with("[mcp_servers.spec-lang]\ncommand = \"spec-lang\"\n"));
    assert_eq!(run(&dir, &["mcp"]), (0, String::new()), "a client that goes away at once");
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
