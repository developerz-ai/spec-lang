//! A wrong command line ends with exit code 2 and says why; a red program ends
//! with 1. The verdicts on programs are pinned by `golden.rs`.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;
use std::process::Command;

/// Exit code, standard output and standard error of `spec-lang <args>`.
fn run(args: &[&str]) -> (Option<i32>, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_spec-lang")).args(args).output().unwrap();
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    (out.status.code(), text(&out.stdout), text(&out.stderr))
}

#[test]
fn a_wrong_command_line_ends_with_2_and_says_why() {
    let wrong: &[(&[&str], &str)] = &[
        (&[], "usage: spec-lang <command>"),
        (&["frobnicate"], "there is no command `frobnicate`; `spec-lang --help` lists them"),
        (&["tset"], "there is no command `tset`: did you mean `spec-lang test`?"),
        (&["help", "tset"], "did you mean `spec-lang test`?"),
        (&["land"], "name what the change goes into: a branch or a commit"),
        (&["land", "a", "b", "c"], "unexpected argument \"c\""),
        (&["land", "a", "--json", "--markdown"], "--json and --markdown are two forms of one answer"),
        (&["init", "a", "b"], "unexpected argument \"b\""),
        (&["init", "--fast"], "unknown flag --fast"),
        (&["test", "a", "--fast"], "unknown flag --fast"),
        (&["--json", "test"], "there is no command `--json`: what a command takes stands behind it"),
        (&["diff", "HEAD", "--mutate"], "unknown flag --mutate; it is one of `test`"),
        (&["test", "a", "--sed", "3"], "unknown flag --sed: did you mean --seed?"),
        (&["test", "a", "--seed"], "--seed needs a value\n`spec-lang help test` says what it takes"),
        (&["test", "a", "--runs", "many"], "--runs: not a number: many"),
        (&["test", "a", "--runs", "0"], "--runs: at least 1"),
        (&["test", "a", "--seeds", "3..=1"], "--seeds takes the first and the last"),
        (&["test", "a", "--seeds", "0..=1", "--seed", "1"], "--seeds names every seed"),
        (&["test", "a", "--on", "cobol"], "one of rust"),
        (&["test", "a", "--deny", "errors"], "--deny takes `warnings`"),
        (&["test", "a", "--digests"], "--digests needs --json"),
        (&["view", "a", "b", "c"], "unexpected argument \"c\""),
        (&["view", "a/b", "c", "--fast"], "unknown flag --fast"),
        (&["view", "a/b", "--as", "diagram", "--fast"], "unknown flag --fast"),
        (&["view", "a/b", "--as", "diagram"], "--as diagram needs --kind"),
        (&["view", "a/b", "--as", "diagram", "--kind", "pie"], "unknown diagram kind `pie`"),
        (&["view", "a/b", "c", "--kind", "calls"], "--kind goes with --as diagram"),
        (&["view", "a/b", "--as", "prose"], "--as takes `pseudo` or `diagram`"),
        (&["edit", "a"], "say one thing to do: --replace"),
        (&["edit", "a", "--fast"], "unknown flag --fast"),
        (&["edit", "a", "--remove", "x", "--rename", "y", "--to", "z"], "say one thing to do"),
        (&["edit", "a", "--remove", "x", "--with", "y"], "--remove takes no --with"),
        (&["edit", "a", "--replace", "x"], "`replace` needs `with`"),
        (&["edit", "a", "--remove", "x", "--reads", "y"], "--reads takes name=handle"),
        (&["edit", "a", "-", "--remove", "x"], "the edits come from flags or from standard input"),
        (&["edit", "a", "-"], "standard input: "),
        (&["edit", "a", "b", "--remove", "x"], "unexpected argument \"b\""),
        (&["diff"], "name what to compare with: a folder, a .slg file or a commit"),
        (&["diff", "a", "b", "c"], "unexpected argument \"c\""),
        (&["diff", "a", "--fast"], "unknown flag --fast"),
        (&["diff", "a", "--json", "--markdown"], "--json and --markdown are two forms of one answer"),
        (&["diff", "a", "--runs", "0"], "--runs: at least 1"),
        (&["edges"], "name a fn or a rule"),
        (&["edges", "a/b", "c", "d"], "unexpected argument \"d\""),
        (&["edges", "a", "--markdown"], "unknown flag --markdown"),
        (&["ask", "a", "--markdown"], "unknown flag --markdown"),
        (&["fill", "a/b", "c", "d"], "unexpected argument \"d\": one hole at a time"),
        (&["fill", "a", "--write", "x"], "--write: not a number: x"),
        (&["laws", "a", "--write", "x"], "--write: not a number: x"),
        (&["laws", "a", "--why", "x"], "--why goes with --write: it is the reason of the law that is written"),
        (&["prove", "a", "--fast"], "unknown flag --fast"),
        (&["prove", "a", "--budget", "0"], "--budget: at least 1"),
        (&["prove", "a", "b", "--check"], "--check compares the evidence of the whole program"),
        (&["story"], "name a check, or a declaration or a module whose checks to tell"),
        (&["story", "a", "--only", "b"], "unknown flag --only"),
        (&["story", "a", "--json", "--markdown"], "--json and --markdown are two forms of one answer"),
        (&["build", "a", "--out", "o", "--fast"], "unknown flag --fast"),
        (&["build", "a", "--batch"], "--batch needs --out"),
        (&["build", "a", "--target", "ts"], "an app says its own"),
        (&["build", "a", "--out", "--json"], "--out needs a value"),
        (&["build", "a", "--out", "o", "--tests"], "--tests needs one --target"),
        (&["build", "a", "--out", "o", "--tests", "--target", "cobol"], "no printer for target \"cobol\": one of rust"),
        (&["mcp", "a", "--json"], "unknown flag --json"),
        (&["lsp", "a"], "unexpected argument \"a\""),
        (&["lir", "a", "--seed", "1"], "--seed goes with --eval"),
        (&["lir", "a", "--eval", "--fast"], "unknown flag --fast"),
        (&["parse", "a", "--fast"], "unknown flag --fast"),
        (&["completions"], "which shell?"),
        (&["completions", "tcsh"], "one of bash, zsh, fish"),
    ];
    for (args, why) in wrong {
        let (code, out, err) = run(args);
        assert_eq!((code, out.as_str()), (Some(2), ""), "{args:?}");
        assert!(err.contains(why), "{args:?}: {err}");
    }
}

#[test]
fn a_program_that_is_not_there_is_an_error_of_the_parse_stage() {
    let (code, out, err) = run(&["test", "no/such/program"]);
    assert_eq!((code, err.as_str()), (Some(1), ""));
    assert!(out.contains("error[E-LOAD]: no/such/program: no such file or directory"), "{out}");
}

#[test]
fn a_version_is_a_line() {
    let version = format!("spec-lang {}", env!("CARGO_PKG_VERSION"));
    let (code, out, err) = run(&["--version"]);
    assert_eq!((code, err.as_str(), out.lines().count()), (Some(0), "", 1));
    assert!(out.starts_with(&version), "{out}");
}

/// Without a project a command means the nearest directory upward that has a lock file; without one of those, the
/// directory it runs in.
#[test]
fn a_command_that_names_no_project_finds_it_by_its_lock_file() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("usage-nearest");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("shop/deep")).unwrap();
    std::fs::write(dir.join("top.slg"), "fn one() -> Int = 1;\ntest one_is_one = { one() -> 1; }\n").unwrap();
    std::fs::write(dir.join("shop/stock.slg"), "fn two() -> Int = 2;\n").unwrap();
    let view = |name: &str| {
        let bin =
            Command::new(env!("CARGO_BIN_EXE_spec-lang")).args(["view", name]).current_dir(dir.join("shop")).output();
        let out = bin.unwrap();
        let said = String::from_utf8(out.stdout).unwrap();
        // Without the handle at the end.
        let line = said.lines().next().and_then(|line| line.rsplit_once("  ")).map_or("", |(line, _)| line);
        (out.status.code(), line.to_string())
    };
    assert_eq!(view("two"), (Some(0), "stock.two  fn  ./stock.slg:1:1".into()));
    assert_eq!(view("one"), (Some(1), String::new()), "the lock file says what the project is");
    std::fs::write(dir.join("spec-lang.lock"), "{\"format\": 1}").unwrap();
    assert_eq!(view("two").1, "shop.stock.two  fn  ../shop/stock.slg:1:1");
    assert_eq!(view("one").0, Some(0));
    // A file of it is that by each of its names, also where only the current directory says what is above.
    let whole = dir.join("shop/stock.slg");
    for name in ["stock.slg", "./stock.slg", whole.to_str().unwrap()] {
        let mut ask = Command::new(env!("CARGO_BIN_EXE_spec-lang"));
        let out = ask.args(["ask", name, "--no-cache"]).current_dir(dir.join("shop")).output().unwrap();
        assert!(String::from_utf8_lossy(&out.stdout).contains("what it answers: shop.stock.two"), "{name}: {out:?}");
    }
    std::fs::write(dir.join("spec-lang.lock"), "{\"format\": 1, \"claims\": {}}").unwrap();
    assert_eq!(view("one").0, Some(1), "a lock file nobody can read stops every command");
}

/// A project that is one file has its libraries above it, however the file is named.
#[test]
fn a_file_finds_its_libraries_by_every_name_it_has() {
    let home = Path::new(env!("CARGO_TARGET_TMPDIR")).join("usage-names");
    let _ = std::fs::remove_dir_all(&home);
    for (file, text) in
        [("libs/greet/contract.slg", "pub fn hello(who: Text) -> Text = \"hello {who}\";\n"), ("app/app.slg", GREETS)]
    {
        std::fs::create_dir_all(home.join(file).parent().unwrap()).unwrap();
        std::fs::write(home.join(file), text).unwrap();
    }
    let whole = home.join("app/app.slg");
    for name in ["app.slg", ".", "./app.slg", whole.to_str().unwrap()] {
        for (verb, args) in [
            ("test", &["--no-cache"][..]),
            ("build", &["--out", "../out"]),
            ("edit", &["--rename", "say", "--to", "said", "--dry-run", "--no-cache"]),
            ("view", &["say"]),
        ] {
            let mut command = Command::new(env!("CARGO_BIN_EXE_spec-lang"));
            let out = command.arg(verb).arg(name).args(args).current_dir(home.join("app")).output().unwrap();
            let said = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
            assert!(out.status.success(), "spec-lang {verb} {name}: {said}");
        }
    }
}

const GREETS: &str = "\
use cli;
use greet;
@on(cli(\"say\"))
rule say() = { out.line(greet.hello(\"Ana\")); }
@target(ts)
@bin(\"greets\")
app Greets(rules: [say]);
";
