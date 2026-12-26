//! What `spec-lang build` says of an app beside its files: how it is started, and what it forgets.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_wire::{Json, shown};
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
    let out = shown(&out);
    let start = if cfg!(windows) { "it does not run on Windows; on Linux or macOS" } else { "start it" };
    let lines = [
        format!("tally.Forgets  {files} files -> {out}/Forgets"),
        format!("{start}: {out}/Forgets/bin/build && {out}/Forgets/dist/tally"),
        format!("check it: {out}/Forgets/bin/check"),
        "forgets when it ends: tally.marks, tally.days; `@store(file(\".tally.json\"))` on the app keeps it".into(),
        format!("tally.Keeps  {files} files -> {out}/Keeps"),
        format!("{start}: {out}/Keeps/bin/build && {out}/Keeps/dist/tally"),
        format!("check it: {out}/Keeps/bin/check"),
    ];
    assert_eq!(said.lines().collect::<Vec<_>>(), lines);
}

/// Whoever copies such a line has one command, whatever the folder is called.
#[test]
fn a_command_is_whole_where_a_folder_has_a_space_in_its_name() {
    const SERVES: &str = "\
use http;
state n: Int = 0;
@access(true)
@on(http.post(\"/n\"))
@uses(n.write)
pub rule more() = { n = n + 1; }
@target(ts)
@bin(\"look\")
app Look(rules: [more]);
test one = { more(); n -> 1; }
";
    let after = |said: &str, words: &str| said.lines().find_map(|l| l.split_once(words)).map(|(_, c)| c.to_string());
    let typed = |out: &Path, file: &str| format!("'{}/{file}'", shown(out).replace('\'', r"'\''"));
    let project = project("spaced", SERVES);
    let (said, out) = build(&project, "of ana's app", &[]);
    let start = if cfg!(windows) { "on Linux or macOS: " } else { "start it: " };
    let app = typed(&out, "Look/dist/look");
    assert_eq!(after(&said, start), Some(format!("{} && {app}", typed(&out, "Look/bin/build"))), "{said}");
    assert_eq!(after(&said, "check it: "), Some(typed(&out, "Look/bin/check")), "{said}");
    assert_eq!(after(&said, "serve it: "), (!cfg!(windows)).then(|| format!("{app} serve")), "{said}");
    let (said, out) = build(&project, "of ana's tests", &["--tests", "--target", "ts"]);
    assert_eq!(after(&said, "run them: "), Some(typed(&out, "bin/test")), "{said}");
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

/// One that an app names runs there, and in the other apps nobody misses it.
#[test]
fn a_timer_that_no_app_names_is_said_and_no_mistake() {
    let app = |rules: &str| {
        let beat =
            |name: &str| format!("@on(every(1s))\n@uses(out.write)\nrule {name}() = {{ out.line(\"{name}\"); }}\n");
        let source = format!(
            "use cli;\n{}{}@on(cli(\"say\"))\nrule say() = {{ }}\n@target(ts)\n@bin(\"beats\")\napp Beats(rules: [{rules}]);\n\
             @target(ts)\n@bin(\"says\")\napp Says(rules: [say]);\n",
            beat("quick"),
            beat("slow"),
        );
        build(&project(&format!("beats{}", rules.len()), &source), &format!("beats{}", rules.len()), &["--app", "Says"])
            .0
    };
    let last = |said: String| said.lines().last().map(String::from);
    let both = "not in this app: the timers `tally.quick`, `tally.slow`; name them under `rules:` to have them run";
    assert_eq!(last(app("say")).as_deref(), Some(both));
    let one = "not in this app: the timer `tally.slow`; name it under `rules:` to have it run";
    assert_eq!(last(app("say, quick")).as_deref(), Some(one));
    assert!(!app("say, quick, slow").contains("timer"), "the other app has them");
}

/// What `spec-lang build` refuses for what an app names, `spec-lang test` says before: nobody finds out behind a green gate.
#[test]
fn what_a_build_refuses_of_an_app_is_a_warning_of_test() {
    let caller = "use cli;
use http;
state n: Map[Id[User], Int] = Map();
@on(cli(\"put\"))
@on(http.post(\"/n\"))
@access(true)
@uses(n.write)
pub rule put(by: Id[User], no: Int) = { n[by] = no; }
@target(ts) @bin(\"a\") app InTs(rules: [put]);
@target(ruby) @bin(\"a\") app InRuby(rules: [put]);
";
    let one = |app: &str| format!("use cli;\n@on(cli(\"hi\"))\nrule hi() = {{ out.line(\"hi\"); }}\n{app}\n");
    for (name, source, says) in [
        ("caller", caller.to_string(), "a `by`, and the app names nothing that says who it is"),
        (
            "twice",
            one("@on(cli(\"hi\"))\nrule ho() = { out.line(\"ho\"); }\n@target(cpp) @bin(\"hi\") app Hi(rules: [hi, ho]);"),
            "a second rule with the command `hi`, which is that of `tally.hi`",
        ),
        (
            "own",
            one("@on(cli(\"serve\"))\nrule ho() = { out.line(\"ho\"); }\n@on(http.get(\"/n\"))\n@access(true)\nfn n() -> Int = 1;\n\
                 @target(rust) @bin(\"hi\") app Hi(rules: [hi, ho], queries: [n]);")
            .replace("use cli;", "use cli;\nuse http;"),
            "the command `serve`, which an app has itself that stays",
        ),
        ("printer", one("@target(go) @bin(\"hi\") app Hi(rules: [hi]);"), "no printer for `@target(go)`"),
        ("target", one("@bin(\"hi\") app Hi(rules: [hi]);"), "an app says which language it is printed in"),
        (
            "library",
            one("@on(irq(1))\nrule up() = { }\n@target(ts) @bin(\"hi\") app Hi(rules: [hi, up]);")
                .replace("use cli;", "use cli;\nuse embedded;"),
            "library `embedded` has no runtime for ts",
        ),
    ] {
        let dir = project(&format!("foretold-{name}"), &source);
        let run = |args: &[&str]| {
            let mut command = Command::new(env!("CARGO_BIN_EXE_spec-lang"));
            let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("build-foretold");
            let to: &[&Path] = if args[0] == "build" { &[Path::new("--out"), &out] } else { &[] };
            let ran = command.arg(args[0]).arg(&dir).args(&args[1..]).args(to).output().unwrap();
            (ran.status.code(), String::from_utf8(ran.stdout).unwrap())
        };
        let told = |args: &[&str]| {
            let said = run(args).1;
            let reply = Json::parse(&said).unwrap();
            let all = reply.get("diagnostics").and_then(Json::as_arr).unwrap();
            let of = |d: &Json, key: &str| d.get(key).map(Json::to_string).unwrap_or_default();
            // What a build refuses has the code of an error, also as a warning; the lints of these programs are not asked.
            let about = all.iter().filter(|d| of(d, "code").starts_with("\"E-"));
            about.map(|d| [of(d, "code"), of(d, "message"), of(d, "at")]).collect::<Vec<_>>()
        };
        let refused = told(&["build", "--json"]);
        assert!(refused.iter().any(|d| d[1].contains(says)), "{name}: {refused:?}");
        let mut once = refused.clone();
        once.dedup();
        assert_eq!(told(&["test", "--json"]), once, "{name}");
        assert_eq!(run(&["test"]).0, Some(0), "{name}: a warning");
        assert_eq!(run(&["test", "--deny", "warnings"]).0, Some(1), "{name}");
    }
}

/// The reply of a command goes nowhere: `build` says so with what it printed. To `test` the rule is right, for others call it.
#[test]
fn a_reply_that_a_shell_does_not_show_is_said() {
    let source = "use cli;
use http;
state n: Int = 0;
@on(cli(\"up\"))
rule up() -> Int = { n = n + 1; return n; }
@on(cli(\"say\"))
rule say() = { out.line(\"{up()}\"); }
test it_goes_up = { up() -> 1; }
@target(ts) @bin(\"up\") app InTs(rules: [up, say]);
@target(ruby) @bin(\"up\") app InRuby(rules: [up, say]);
";
    let dir = project("unheard", source);
    let (said, _) = build(&dir, "unheard", &["--app", "InTs"]);
    let line = "nobody sees the reply of `tally.up`: a command shows what its rule says by `out.line(..)`";
    assert_eq!(said.lines().last(), Some(line));
    let mut test = Command::new(env!("CARGO_BIN_EXE_spec-lang"));
    let ran = test.arg("test").arg(&dir).args(["--deny", "warnings"]).output().unwrap();
    assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stdout));
}

/// The library that listens names the note too.
#[test]
fn a_server_without_a_store_forgets_too_and_says_how_it_listens() {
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
    let (said, out) = build(&project, "server", &[]);
    // On Windows nothing that is printed runs, and the line that says so stands in its place.
    let serves = said.contains(&format!("\nserve it: {}/Wall/dist/wall serve\n", out.display()));
    assert_eq!(serves, !cfg!(windows), "{said}");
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

/// A program with a folder and a library of its own, in all four languages.
const COUNT: &str = "\
use cli;
use shelf.next;
use deep.down.twice;
state marks: Int = 0;
@on(cli(\"mark\"))
rule mark() = { marks = twice(next(marks)); }
@target(ts)
@bin(\"count\")
app InTs(rules: [mark]);
@target(rust)
@bin(\"count\")
app InRust(rules: [mark]);
@target(ruby)
@bin(\"count\")
app InRuby(rules: [mark]);
@target(cpp)
@bin(\"count\")
app InCpp(rules: [mark]);
";

/// Whoever reads a printed project learns nothing of the machine it was printed on: not where the program was, nor whose.
#[test]
fn a_printed_project_says_nothing_of_where_the_program_was() {
    let home = Path::new(env!("CARGO_TARGET_TMPDIR")).join("home-of-ana");
    let _ = std::fs::remove_dir_all(&home);
    let program = home.join("count");
    for (file, text) in [
        ("libs/shelf/contract.slg", "pub fn next(n: Int) -> Int = n + 1;\n"),
        ("count/deep/down.slg", "pub fn twice(n: Int) -> Int = n * 2;\n"),
        ("count/tally.slg", COUNT),
    ] {
        std::fs::create_dir_all(home.join(file).parent().unwrap()).unwrap();
        std::fs::write(home.join(file), text).unwrap();
    }
    let (_, out) = build(&program, "whole", &[]);
    let inside = Command::new(env!("CARGO_BIN_EXE_spec-lang")).arg("build").current_dir(&program).output().unwrap();
    assert!(inside.status.success(), "{}", String::from_utf8_lossy(&inside.stderr));

    let files = files_below(&out);
    assert_eq!(files.len(), files_below(&program.join("out")).len());
    let read = |path: &Path| String::from_utf8_lossy(&std::fs::read(path).unwrap()).into_owned();
    let mut origins = std::collections::BTreeSet::new();
    for file in &files {
        let (text, name) = (read(file), file.strip_prefix(&out).unwrap());
        assert!(!text.contains("home-of-ana"), "{}", name.display());
        assert_eq!(text, read(&program.join("out").join(name)), "{} is another one from inside", name.display());
        for line in text.lines().filter(|_| name.ends_with("provenance.json")) {
            let Ok(span) = Json::parse(line.trim_end_matches(',')) else { continue };
            let origin = span.get("origin").and_then(Json::as_str).unwrap().to_string();
            origins.insert(origin.rsplit_once(':').unwrap().0.to_string());
        }
    }
    for own in ["tally.slg", "deep/down.slg", "shelf/contract.slg"] {
        assert!(origins.contains(own), "{own} is not in {origins:?}");
    }
}

fn files_below(dir: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(dir).unwrap().map(|entry| entry.unwrap().path());
    entries.flat_map(|path| if path.is_dir() { files_below(&path) } else { vec![path] }).collect()
}

/// An older copy of a library above the project goes before the toolchain's, and nobody would look for it there.
#[test]
fn a_library_that_is_taken_for_one_of_the_toolchain_is_said() {
    let home = Path::new(env!("CARGO_TARGET_TMPDIR")).join("stands-in");
    let _ = std::fs::remove_dir_all(&home);
    let (own, copy) = (Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libs/cli"), home.join("libs/cli"));
    for file in files_below(&own) {
        let to = copy.join(file.strip_prefix(&own).unwrap());
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::copy(&file, to).unwrap();
    }
    std::fs::create_dir_all(home.join("app")).unwrap();
    std::fs::write(home.join("app/tally.slg"), TALLY).unwrap();
    let said = |verb: &str, args: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_spec-lang"));
        let ran = command.arg(verb).arg(home.join("app")).args(args).output().unwrap();
        String::from_utf8(ran.stdout).unwrap() + &String::from_utf8(ran.stderr).unwrap()
    };
    let line = format!("`cli` comes from {}, not from this toolchain\n", shown(copy.canonicalize().unwrap()));
    let key = |verb: &str| {
        let reply = Json::parse(&said(verb, &["--json"])).unwrap();
        reply.get("result").and_then(|r| r.get("ownLibraries")).map(Json::to_string)
    };
    let add = |file: &str, text: &str| {
        let old = std::fs::read_to_string(copy.join(file)).unwrap();
        std::fs::write(copy.join(file), old + text).unwrap();
    };

    assert!(!said("test", &[]).contains("comes from") && !said("build", &[]).contains("comes from"), "it is the same");
    assert_eq!((key("test"), key("build")), (None, None));
    // What `test` reads is as it was; what the app is printed with is not.
    add("real/ts/index.ts", "// older\n");
    assert!(!said("test", &[]).contains(&line));
    let build = said("build", &[]);
    assert_eq!(build.matches(&line).count(), 1, "{build}");
    assert!(key("build").is_some_and(|all| all.starts_with(r#"[{"name":"cli","from":""#)));
    add("vocab.slg", "// older\n");
    assert!(said("test", &[]).contains(&line) && key("test").is_some());
    // An error is where it matters most.
    add("vocab.slg", "note later();\n");
    std::fs::write(home.join("app/tally.slg"), "use cli;\nfn none() -> Int = cli.nothing();\n").unwrap();
    let red = said("test", &[]);
    assert!(red.contains("error[") && red.contains(&line), "{red}");
}

/// A name that something else has where the executable is put: `cargo` and `ninja` would refuse the project, or put one over
/// the other.
#[test]
fn an_executable_has_no_name_that_the_build_has_for_something_else() {
    for (target, bin, says) in [
        ("rust", "build", "beside it Cargo has its folder `build`"),
        ("rust", "Deps", "beside it Cargo has its folder `deps`"),
        ("rust", "checks", "the one that runs the program's checks is `checks`"),
        ("rust", "checks.d", "beside it Cargo writes `checks.d`"),
        ("rust", "libprogram.rlib", "beside it Cargo writes `libprogram.*`"),
        ("cpp", "test", "the build has something else in `build/`, `test`"),
        ("cpp", "checks", "the build has something else in `build/`, `checks`"),
        ("cpp", "lib_cli_test", "the build has something else in `build/`, `lib_*`"),
        ("cpp", "build.ninja", "the build has something else in `build/`, `build.ninja`"),
    ] {
        let source = format!(
            "use cli;\n@on(cli(\"hi\"))\nrule hi() = {{ out.line(\"hi\"); }}\n@target({target})\n@bin(\"{bin}\")\napp Hi(rules: [hi]);\n"
        );
        let project = project(&format!("taken-{target}-{bin}"), &source);
        let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("build-taken");
        let ran =
            Command::new(env!("CARGO_BIN_EXE_spec-lang")).arg("build").arg(&project).arg("--out").arg(&out).output();
        let ran = ran.unwrap();
        let said = String::from_utf8_lossy(&ran.stderr) + String::from_utf8_lossy(&ran.stdout);
        assert_eq!(ran.status.code(), Some(1), "{said}");
        assert!(
            said.contains("error[E-UNSUPPORTED]") && said.contains(&format!("an executable named `{bin}`: {says}")),
            "{said}"
        );
    }
}
