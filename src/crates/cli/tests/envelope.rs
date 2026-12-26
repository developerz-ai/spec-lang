//! `--json`: whatever the verb and however it ends, one object of one form on one line, and the exit code that goes
//! with it.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_wire::{Json, shown};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The reply to `spec-lang <verb> <project> <args> --json`, with its exit code.
fn ask(verb: &str, project: &str, args: &[&str]) -> (Json, i32) {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut command = Command::new(env!("CARGO_BIN_EXE_spec-lang"));
    let no_cache: &[&str] = if ["test", "edit"].contains(&verb) { &["--no-cache"] } else { &[] };
    let out = command.arg(verb).arg(repo.join(project)).args(args).args(no_cache).arg("--json").output().unwrap();
    let (said, noise) = (String::from_utf8(out.stdout).unwrap(), String::from_utf8(out.stderr).unwrap());
    assert_eq!((said.matches('\n').count(), said.ends_with('\n'), noise.as_str()), (1, true, ""), "{verb}: {said}");
    (Json::parse(&said).unwrap(), out.status.code().unwrap())
}

fn keys(object: &Json) -> Vec<&str> {
    object.as_obj().unwrap().iter().map(|(key, _)| key).collect()
}

fn text<'a>(object: &'a Json, key: &str) -> &'a str {
    object.get(key).and_then(Json::as_str).unwrap_or_else(|| panic!("no text `{key}` in {object}"))
}

fn list<'a>(object: &'a Json, key: &str) -> &'a [Json] {
    object.get(key).and_then(Json::as_arr).unwrap_or_else(|| panic!("no list `{key}` in {object}"))
}

fn out(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("envelope-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

const TODO: &str = "pocs/todo-app/src";
/// Not in the grammar; no such name; breaks a rule of the language.
const PARSE: &str = "src/golden/E-PARSE/bare-range";
const LOAD: &str = "src/golden/E-NAME-UNKNOWN/misspelt";
const CHECK: &str = "src/golden/E-CLAIM/initial-value";
/// A call no test makes breaks a claim.
const PROVE: &str = "src/golden/E-CLAIM/prove-one-past-the-end";

#[test]
fn every_verb_answers_in_one_form() {
    let dir = out("form");
    let dir = dir.to_str().unwrap();
    /// Verb, project and arguments; whether all is well; the keys of the result.
    type Asked<'a> = (&'a str, &'a str, &'a [&'a str], bool, &'a [&'a str]);
    let asked: [Asked<'_>; 28] = [
        ("test", TODO, &["--runs", "1", "--traces", "1"], true, &["stage", "settings", "counts", "checks", "cost"]),
        ("test", "src/golden/F-CASE/refusal", &[], false, &["stage", "settings", "counts", "checks", "cost"]),
        ("test", PARSE, &[], false, &["stage"]),
        ("test", LOAD, &[], false, &["stage"]),
        ("test", CHECK, &[], false, &["stage"]),
        (
            "view",
            TODO,
            &["board.tasks"],
            true,
            &["decl", "kind", "pub", "at", "handle", "source", "names", "namedBy", "checks"],
        ),
        ("view", TODO, &["--as", "pseudo"], true, &["text"]),
        ("view", TODO, &["--as", "diagram", "--kind", "calls", "--format", "json"], true, &["text"]),
        ("view", TODO, &["nowhere"], false, &["why"]),
        ("view", LOAD, &["f"], false, &["stage"]),
        (
            "edit",
            TODO,
            &["--dry-run", "--rename", "board.done", "--to", "finish"],
            true,
            &["written", "changed", "moved", "follow", "checks"],
        ),
        ("edit", TODO, &["--dry-run", "--remove", "board.tasks"], false, &["written", "stage", "changed", "removed"]),
        ("edit", TODO, &["--dry-run", "--remove", "board.none"], false, &["written"]),
        ("prove", PROVE, &["next"], false, &["counts", "trusts", "declarations", "laws", "notSeen", "ledger"]),
        ("prove", PROVE, &["nowhere"], false, &["why"]),
        ("prove", CHECK, &[], false, &["stage"]),
        (
            "ask",
            "src/corpus/f04-int-edges",
            &[],
            true,
            &["questions", "tried", "waiting", "unnoticed", "alike", "unsaid", "hidden", "undecided"],
        ),
        ("ask", "src/golden/F-CASE/refusal", &[], false, &["why"]),
        (
            "fill",
            "src/golden/F-BLOCKED/hole",
            &["--budget", "300000"],
            true,
            &["hole", "bodies", "questions", "alike", "looked"],
        ),
        ("fill", TODO, &[], true, &["holes"]),
        ("fill", TODO, &["nowhere"], false, &["why"]),
        (
            "laws",
            "src/corpus/f02-sums",
            &[],
            true,
            &["offers", "guesses", "held", "said", "idle", "beside", "broke", "unseen", "tried", "waiting"],
        ),
        ("laws", TODO, &["nowhere"], false, &["why"]),
        ("laws", LOAD, &[], false, &["stage"]),
        ("build", TODO, &["--app", "TodoRuby", "--out", dir], true, &["outputs"]),
        ("build", TODO, &["--target", "ruby", "--tests", "--out", dir], true, &["outputs"]),
        ("build", TODO, &["--app", "Nowhere", "--out", dir], false, &["why"]),
        ("build", CHECK, &["--out", dir], false, &["stage"]),
    ];
    for (verb, project, args, ok, result) in asked {
        let what = format!("{verb} {project} {args:?}");
        let (reply, code) = ask(verb, project, args);
        assert_eq!(keys(&reply), ["verb", "ok", "program", "result", "diagnostics"], "{what}");
        assert_eq!(
            (text(&reply, "verb"), reply.get("ok"), code),
            (verb, Some(&Json::from(ok)), i32::from(!ok)),
            "{what}"
        );
        assert_eq!(keys(reply.get("result").unwrap()), result, "{what}");
        // The program has a handle as soon as every name in it resolves.
        let handle = reply.get("program").and_then(Json::as_str);
        let is_program = project != PARSE && project != LOAD && !(verb == "edit" && !ok);
        assert_eq!(handle.is_some_and(|h| h.starts_with("g:")), is_program, "{what}");
    }
}

#[test]
fn a_program_with_errors_says_which_stage_they_stop() {
    for (project, stage) in [(PARSE, "parse"), (LOAD, "check"), (CHECK, "check")] {
        let (reply, _) = ask("test", project, &[]);
        assert_eq!(text(reply.get("result").unwrap(), "stage"), stage, "{project}");
        assert!(!list(&reply, "diagnostics").is_empty(), "{project}");
    }
}

/// A check points at its diagnostic; one no check points at is a warning, when the tests ran.
#[test]
fn a_check_points_at_what_it_found() {
    let (reply, _) = ask("test", "src/golden/F-CASE/refusal", &[]);
    let (result, diagnostics) = (reply.get("result").unwrap(), list(&reply, "diagnostics"));
    let mut failed = 0;
    for check in list(result, "checks") {
        let found = check.get("diagnostic").map(|i| &diagnostics[usize::try_from(i.as_int().unwrap()).unwrap()]);
        assert_eq!(found.is_some(), text(check, "status") != "pass", "{check}");
        let Some(found) = found else { continue };
        let named = format!("{} {}", text(found, "decl"), text(found, "at"));
        assert_eq!(text(check, "check"), named);
        failed += 1;
    }
    assert_eq!(result.get("counts").unwrap().get("failed"), Some(&Json::from(failed)));
    assert_eq!(failed, diagnostics.len());
}

#[test]
fn every_diagnostic_says_its_family_and_the_first_of_a_code_teaches_it() {
    let (reply, _) = ask("test", "src/golden/F-CASE/refusal", &[]);
    let diagnostics = list(&reply, "diagnostics");
    assert!(diagnostics.len() > 1);
    for (i, d) in diagnostics.iter().enumerate() {
        assert_eq!(text(d, "family"), spec_lang_diag::family(text(d, "code")));
        assert_eq!(d.get("lesson").is_some(), i == 0, "{d}");
    }
}

/// Every check that comes to one line ends there for one reason: one diagnostic, to which each of them points. Two
/// claims that are false are two findings.
#[test]
fn one_cause_is_said_once() {
    let dir = out("cause");
    std::fs::create_dir_all(&dir).unwrap();
    let program = "\
@cases(1 -> 1, 2 -> 1)
fn grown(n: Int) -> Int = 170_141_183_460_469_231_731_687_303_715_884_105_727 + n;

test one = {
  grown(1) -> 1;
}

@cases(1 -> 1, 2 -> 1)
fn twice(n: Int) -> Int = n * 2;
";
    std::fs::write(dir.join("m.slg"), program).unwrap();
    let (reply, _) = ask("test", dir.to_str().unwrap(), &[]);
    let checks = list(reply.get("result").unwrap(), "checks");
    let place = |c: &Json| (text(c, "check").to_string(), c.get("diagnostic").and_then(Json::as_int).unwrap());
    let places: std::collections::BTreeMap<String, i128> = checks.iter().map(place).collect();
    let (first, others) = (places["m.grown case[0]"], [places["m.grown case[1]"], places["m.one"]]);
    assert_eq!(others, [first; 2], "{reply}");
    assert_ne!(places["m.twice case[0]"], places["m.twice case[1]"], "{reply}");
    let related = list(&list(&reply, "diagnostics")[usize::try_from(first).unwrap()], "related");
    assert_eq!(related, ["m.grown case[1]", "m.one"].map(Json::from));
}

/// One app is printed and the other is not: the reply has both, and is not `ok`.
#[test]
fn a_build_says_what_it_wrote_and_what_it_refused() {
    let dir = out("refused");
    std::fs::create_dir_all(&dir).unwrap();
    let app = |target: &str, name: &str| format!("@target({target})\napp {name}(rules: [hi]);\n");
    let rule = "use cli;\n@on(cli(\"hi\"))\n@uses(out.write)\nrule hi() = { out.line(\"hi\"); }\n";
    std::fs::write(dir.join("m.slg"), [rule, &app("cobol", "Old"), &app("ruby", "New")].concat()).unwrap();
    let (reply, code) = ask("build", dir.to_str().unwrap(), &["--out", dir.join("printed").to_str().unwrap()]);
    let outputs = list(reply.get("result").unwrap(), "outputs");
    assert_eq!(outputs.iter().map(|o| text(o, "app")).collect::<Vec<_>>(), ["m.New"]);
    let diagnostics = list(&reply, "diagnostics");
    assert_eq!(diagnostics.iter().map(|d| text(d, "decl")).collect::<Vec<_>>(), ["m.Old"]);
    assert_eq!((reply.get("ok"), code), (Some(&Json::from(false)), 1));
}

/// What a reply says is a function of the program and the question: no time, no path of a temporary file.
#[test]
fn the_same_question_has_the_same_reply() {
    let args = ["--digests", "--runs", "3", "--traces", "3"];
    let (one, _) = ask("test", TODO, &[&args[..], &["--jobs", "1"]].concat());
    let (two, _) = ask("test", TODO, &[&args[..], &["--jobs", "8"]].concat());
    assert_eq!(one, two);
    assert!(list(one.get("result").unwrap(), "checks").iter().all(|c| c.get("digest").is_some()));
}

/// A limit that nothing here can judge is said where it stands: in the reply, and at the end of the text.
#[test]
fn a_limit_that_only_reports_is_listed() {
    let (reply, _) = ask("test", "src/corpus/world-crash", &[]);
    let [stated] = list(reply.get("result").unwrap(), "stated") else { panic!("{reply}") };
    assert_eq!((text(stated, "decl"), text(stated, "claim")), ("post.without", "@within(5s)"));
    let project = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/world-crash");
    let out = Command::new(env!("CARGO_BIN_EXE_spec-lang")).args(["test", "--no-cache"]).arg(project).output().unwrap();
    let said = String::from_utf8(out.stdout).unwrap();
    assert!(said.contains("stated of post.without, measured by nothing here: @within(5s)\n"), "{said}");
}

/// Whatever sign a project was typed with, a reply has `/`, and a command takes what stands there.
#[test]
fn a_path_of_a_reply_goes_back_into_a_command() {
    let home = out("paths");
    for (file, text) in [("one/shop/stock.slg", "fn two() -> Int = one();\n"), ("other/here.slg", "")] {
        std::fs::create_dir_all(home.join(file).parent().unwrap()).unwrap();
        std::fs::write(home.join(file), text).unwrap();
    }
    let run = |args: &[&str]| {
        let ran = Command::new(env!("CARGO_BIN_EXE_spec-lang")).args(args).current_dir(home.join("other")).output();
        ran.map(|out| (out.status.code(), String::from_utf8(out.stdout).unwrap())).unwrap()
    };
    // Out of the current folder, and from the root: on Windows that begins with a drive.
    let whole = shown(home.join("one"));
    let mut typed = vec![("../one".to_string(), "../one"), (whole.clone(), &whole)];
    if cfg!(windows) {
        assert!(whole[1..].starts_with(":/"), "{whole}");
        typed.extend([(r"..\one".to_string(), "../one"), (whole.replace('/', r"\"), &whole)]);
    }
    for (project, said) in typed {
        let (code, reply) = run(&["test", &project, "--json"]);
        let reply = Json::parse(&reply).unwrap();
        let file = text(list(&reply, "diagnostics")[0].get("span").unwrap(), "file");
        assert_eq!((code, file), (Some(1), format!("{said}/shop/stock.slg").as_str()), "{project}");
        assert_eq!(run(&["fmt", "--check", file]).0, Some(0), "{file}");
    }
}
