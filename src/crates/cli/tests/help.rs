//! What the help says is so: every command is listed, and every example does what it is an example of.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn run(dir: &Path, args: &[String]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_spec-lang")).args(args).current_dir(dir).stdin(Stdio::null()).output().unwrap()
}

/// Standard output of a command that ends with 0.
fn said(args: &[&str]) -> String {
    let out = run(Path::new("."), &args.iter().map(|a| a.to_string()).collect::<Vec<_>>());
    assert_eq!((out.status.code(), out.stderr.len()), (Some(0), 0), "{args:?}");
    String::from_utf8(out.stdout).unwrap()
}

fn commands() -> Vec<String> {
    let overview = said(&["--help"]);
    let lines = overview.lines().filter_map(|line| line.strip_prefix("  ")).filter(|l| !l.starts_with("spec-lang "));
    let own = overview.split("itself: ").nth(1).unwrap().trim_end().trim_end_matches('.').split(", ");
    lines.filter_map(|line| line.split(' ').next()).chain(own).map(str::to_string).collect()
}

#[test]
fn every_command_is_listed_and_has_a_help_of_its_own() {
    let commands = commands();
    assert!(commands.len() > 10, "{commands:?}");
    assert_eq!(said(&["help"]), said(&["--help"]));
    for command in &commands {
        let own = said(&[command, "--help"]);
        assert!(own.contains(&format!("\nusage: spec-lang {command}")), "{command}: {own}");
        assert_eq!(own, said(&["help", command]));
    }
}

/// The command lines of the examples, without what stands behind them to explain or to redirect.
fn examples(help: &str) -> Vec<Vec<String>> {
    let examples = help.split_once("\nExamples\n").map_or("", |(_, examples)| examples);
    let lines = examples.lines().filter(|line| line.starts_with("  spec-lang "));
    lines.map(|line| words(line.trim_start().split("  ").next().unwrap().split(" > ").next().unwrap())).collect()
}

/// A command line as a shell splits it, as far as the examples go.
fn words(line: &str) -> Vec<String> {
    let parts = line.split('\'').enumerate();
    let words = parts.flat_map(|(i, part)| if i % 2 == 1 { vec![part] } else { part.split_whitespace().collect() });
    words.skip(1).map(str::to_string).collect()
}

fn git(dir: &Path, args: &[&str]) {
    let who = ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"];
    let mut git = Command::new("git");
    // Under a git hook these name the repository of the hook.
    for of_a_hook in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_COMMON_DIR", "GIT_OBJECT_DIRECTORY"] {
        git.env_remove(of_a_hook);
    }
    assert!(git.current_dir(dir).args(who).args(args).output().unwrap().status.success(), "{args:?}");
}

/// Keep the project as it is in two commits.
fn commit(dir: &Path) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", "one"]);
    git(dir, &["commit", "-q", "--allow-empty", "-m", "two"]);
}

/// Each in a project as `init` makes it; those of `diff` and `land` in one that has commits.
#[test]
fn every_example_runs() {
    let mut tried = 0;
    for command in commands() {
        for (i, args) in examples(&said(&["help", &command])).iter().enumerate() {
            let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("help-{command}-{i}"));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            // Of its own: `init --ci` writes at the root of the repository that it is in.
            git(&dir, &["init", "-q", "."]);
            if command != "init" {
                assert!(run(&dir, &["init".into()]).status.success());
            }
            if ["diff", "land"].contains(&command.as_str()) {
                commit(&dir);
            }
            if command == "retrace" {
                std::fs::write(dir.join("calls.jsonl"), "{\"world\":{\"version\":1}}\n").unwrap();
            }
            if command == "fmt" {
                std::fs::write(dir.join("README.md"), "```slg\nfn price(n: Int)->Int = n * 2;\n```\n").unwrap();
            }
            if command == "fill" {
                std::fs::write(
                    dir.join("till.slg"),
                    "@cases((2) -> 4, (5) -> 10)\nfn price(n: Int) -> Int = ?price;\n",
                )
                .unwrap();
            }
            // It compares with what is printed, which does not run there.
            if cfg!(windows) && command == "bench" {
                continue;
            }
            let out = run(&dir, args);
            let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
            assert!(out.status.success(), "spec-lang {args:?}\n{}{}", text(&out.stdout), text(&out.stderr));
            tried += 1;
        }
    }
    assert!(tried > 15, "{tried}");
}

/// The app that the help of `build` shows is one.
#[test]
fn the_app_in_the_help_is_built() {
    let help = said(&["help", "build"]);
    let app: Vec<&str> = help.lines().skip_while(|l| *l != "  use cli;").take_while(|l| *l != "Examples").collect();
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("help-app");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    assert!(run(&dir, &["init".into()]).status.success());
    std::fs::write(dir.join("app.slg"), app.join("\n")).unwrap();
    let out = run(&dir, &["build".into()]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(dir.join("out/Cafe/bin/build").is_file());
}

/// Bash reads the completions, and offers what the table has: a command, its flags, and the words a flag takes. On Windows the one
/// that is found first belongs to WSL.
#[cfg(unix)]
#[test]
fn a_shell_completes_commands_flags_and_their_words() {
    let script = said(&["completions", "bash"]);
    let offers = |line: &[&str]| {
        let words = line.iter().map(|w| format!("'{w}'")).collect::<Vec<_>>().join(" ");
        let ask = format!(
            "{script}\nCOMP_WORDS=({words}); COMP_CWORD={}; _spec_lang; echo \"${{COMPREPLY[*]}}\"",
            line.len() - 1
        );
        let out = Command::new("bash").args(["--norc", "-c", &ask]).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stderr), "", "{line:?}");
        String::from_utf8(out.stdout).unwrap().trim_end().to_string()
    };
    assert_eq!(offers(&["spec-lang", "la"]), "land laws");
    assert_eq!(offers(&["spec-lang", "test", "--wa"]), "--watch");
    assert_eq!(offers(&["spec-lang", "test", "--on", "r"]), "rust ruby");
    assert_eq!(offers(&["spec-lang", "test", "--seed", ""]), "", "the shell offers files");
    assert_eq!(offers(&["spec-lang", "help", "comp"]), "completions");
}
