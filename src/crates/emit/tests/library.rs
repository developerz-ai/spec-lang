//! Which runtimes an app gets, and what is refused, on libraries written here.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

mod support;

use spec_lang_diag::Diag;
use spec_lang_emit::library::Runtimes;
use spec_lang_emit::model::{AppModel, Waits};
use spec_lang_emit::project::location;
use support::{Program, SHELL, directory, program};

/// A library with an app shape, which needs something to draw on.
const ARCADE: &str = "@allows(app)\nnote bin(name: Text);\napp Arcade(start: rule);\n";
const APP: &str = "@bin(\"tally\")\napp Tally(rules: [go]);";

fn shell_app(test: &str, conf: &str, body: &str) -> Program {
    let libs = directory(test, &[("shell/vocab.slg", SHELL), ("shell/real/lang/runtime.conf", conf)]);
    program(libs, &[("m", body)])
}

fn of(p: &Program) -> Result<Runtimes, Vec<Diag>> {
    Runtimes::of(&p.lir, &p.facts, p.app(), "lang")
}

fn libraries(r: &Runtimes) -> Vec<&str> {
    r.all().map(|r| r.library.as_str()).collect()
}

fn refusal(r: Result<Runtimes, Vec<Diag>>) -> String {
    let ds = r.expect_err("a refusal");
    assert!(ds.iter().all(|d| d.code == "E-UNSUPPORTED"), "{ds:?}");
    ds.into_iter().map(|d| d.message).collect::<Vec<_>>().join("\n")
}

#[test]
fn a_runtime_is_copied_without_what_is_the_directorys_own() {
    let libs = directory(
        "files",
        &[
            ("shell/vocab.slg", SHELL),
            ("shell/real/lang/runtime.conf", "executable = bin.name\npackage = a 1\npackage = b 2\n"),
            ("shell/real/lang/README.md", "for a reader"),
            ("shell/real/lang/.format", "for an editor"),
            ("shell/real/lang/main.x", "main"),
            ("shell/real/lang/deep/runtime.conf", "a file of the runtime"),
        ],
    );
    let p = program(libs, &[("m", &format!("rule go() = {{ }}\n{APP}"))]);
    let r = of(&p).unwrap();
    assert_eq!(r.executable, "tally");
    assert_eq!(r.runner.all("package").collect::<Vec<_>>(), ["a 1", "b 2"]);
    let paths = |into: &str| r.runner.files(into).unwrap().into_iter().map(|f| f.path).collect::<Vec<_>>();
    assert_eq!(paths("lib/shell"), ["lib/shell/deep/runtime.conf", "lib/shell/main.x"]);
    assert_eq!(paths(""), ["deep/runtime.conf", "main.x"]);
}

#[test]
fn what_only_an_app_that_waits_needs_is_copied_into_none_other() {
    let conf = "executable = bin.name\nwaits = later\nstays = cmd.serve\n";
    let libs = directory(
        "later",
        &[
            ("shell/vocab.slg", SHELL),
            ("shell/real/lang/runtime.conf", conf),
            ("shell/real/lang/later/loop.x", "loop"),
            ("shell/real/lang/later.x", "main"),
        ],
    );
    let body = format!("@on(cmd(\"serve\"))\nrule go() = {{ }}\n@on(cmd(\"list\"))\nrule list() = {{ }}\n{APP}");
    let p = program(libs, &[("m", &body)]);
    let r = of(&p).unwrap();
    let paths = |files: Vec<spec_lang_lir::OutFile>| files.into_iter().map(|f| f.path).collect::<Vec<_>>();
    assert_eq!(paths(r.runner.files("lib").unwrap()), ["lib/later.x"]);
    assert_eq!(paths(r.runner.files_waiting("lib").unwrap()), ["lib/later.x", "lib/later/loop.x"]);
    let waits = |falls| Waits { states: Vec::new(), falls, tasks: Vec::new() };
    let taken = r.takes_waits(&p.lir, &p.facts, p.app(), &waits(true)).expect_err("the command is the app's own");
    assert_eq!(taken.iter().map(|d| d.decl.as_deref()).collect::<Vec<_>>(), [Some("m.go")]);
    assert!(
        r.takes_waits(&p.lir, &p.facts, p.app(), &waits(false)).is_ok(),
        "an app that does not stay has no such command"
    );
}

#[test]
fn a_task_needs_an_app_that_keeps_its_states() {
    let conf = "executable = bin.name\nkeeps = held\n";
    let app = |test: &str, note: &str| {
        let vocab = format!("{SHELL}@allows(app)\nnote held(at: Text);\n");
        let libs = directory(test, &[("shell/vocab.slg", &vocab), ("shell/real/lang/runtime.conf", conf)]);
        let body =
            "state n: Int = 0;\nrule one() = { n = 1; }\ntask work() = { one(); }\nrule go() = { work.start(); }\n";
        program(libs, &[("m", &format!("{body}{note}{APP}"))])
    };
    let asked = |p: &Program| {
        let model = AppModel::waiting(&p.lir, &p.facts, p.app()).unwrap();
        of(p).unwrap().takes_waits(&p.lir, &p.facts, p.app(), &model.waits.expect("a run waits"))
    };
    let lost = asked(&app("unkept", "")).expect_err("a kill would lose the journal");
    assert_eq!(lost.iter().map(|d| d.decl.as_deref()).collect::<Vec<_>>(), [Some("m.work")]);
    assert!(asked(&app("kept", "@held(\"here\")\n")).is_ok());
}

#[test]
fn a_handler_and_a_foreign_call_bring_their_libraries() {
    let libs = directory(
        "needed",
        &[
            ("shell/vocab.slg", SHELL),
            ("shell/real/lang/runtime.conf", "executable = bin.name"),
            ("arcade/vocab.slg", ARCADE),
            ("arcade/real/lang/runtime.conf", "executable = bin.name\nrequires = screen"),
            ("paint/real/lang/runtime.conf", "provides = screen"),
        ],
    );
    let p = program(
        libs,
        &[
            ("tools", "@uses(say.write)\npub rule dot() = foreign c \"paint#Dot\";"),
            ("m", "use arcade;\nuse tools;\nrule go() = { say.line(\"a\"); tools.dot(); }\napp BigGame(start: go);"),
        ],
    );
    let r = of(&p).unwrap();
    assert_eq!(libraries(&r), ["arcade", "shell", "paint"], "the shape's library runs the app");
    assert_eq!(r.provider("screen").map(|r| r.library.as_str()), Some("paint"));
    assert_eq!(r.executable, "big-game", "no `bin` note: the app's name");
}

#[test]
fn a_library_a_runtime_requires_comes_along() {
    let libs = directory(
        "requires",
        &[
            ("shell/vocab.slg", SHELL),
            ("shell/real/lang/runtime.conf", "executable = bin.name\nrequires = json\nrequires = json"),
            ("json/real/lang/runtime.conf", "requires = text\nrequires = shell"),
            ("text/real/lang/runtime.conf", ""),
        ],
    );
    let p = program(libs, &[("m", &format!("rule go() = {{ }}\n{APP}"))]);
    assert_eq!(libraries(&of(&p).unwrap()), ["shell", "json", "text"]);
}

#[test]
fn what_no_runtime_covers_is_refused() {
    let go = format!("rule go() = {{ }}\n{APP}");
    let runs = "executable = bin.name";
    let p = shell_app("role", &format!("{runs}\nrequires = screen"), &go);
    assert_eq!(refusal(of(&p)), "unsupported: app Tally: none of its libraries provides `screen` for lang");
    assert_eq!(of(&p).unwrap_err()[0].span.map(|s| location(&p.lir, s)), Some("m.slg:3".into()));

    let other = refusal(Runtimes::of(&p.lir, &p.facts, p.app(), "other"));
    assert!(other.contains("library `shell` has no runtime for other (libs/shell/real/other/runtime.conf)"), "{other}");

    let p = shell_app("runner", "module = Shell", &go);
    assert!(refusal(of(&p)).contains("no library whose lang runtime runs an app"));

    let p = shell_app("conf", "# a\ngem = ffi", &go);
    assert!(refusal(of(&p)).contains("runtime.conf:2: unknown key `gem`"));

    let p = shell_app("symbol", runs, &format!("@uses(say.write)\nrule dot() = foreign c \"Dot\";\n{go}"));
    assert!(refusal(of(&p)).contains("foreign symbol `Dot` in an app: name its library"));
}

/// Also where a library with a runtime is called like the module.
#[test]
fn a_word_of_the_programs_own_has_no_runtime() {
    let libs = directory(
        "own",
        &[
            ("shell/vocab.slg", SHELL),
            ("shell/real/lang/runtime.conf", "executable = bin.name"),
            ("desk/real/lang/runtime.conf", ""),
        ],
    );
    let desk =
        "@allows(app)\nnote floor(n: Int);\n@uses(bell.write)\nhandler bell {\n  @uses(bell.write)\n  rule ring();\n}";
    let app = |body: &str| {
        let m = format!("use desk;\nrule go() = {{ {body} }}\n@floor(3)\n{APP}");
        program(libs.clone(), &[("desk", desk), ("m", &m)])
    };
    assert_eq!(libraries(&of(&app("")).unwrap()), ["shell"], "a note is data");
    let twice = refusal(of(&app("bell.ring(); bell.ring();")));
    assert_eq!(twice, "unsupported: app Tally: `bell` of module `desk`: only a library brings a runtime");
}

#[test]
fn an_executable_is_a_plain_file_name() {
    for (name, fine) in
        [("a-b_2.x", true), ("../up", false), ("..", false), ("-rf", false), ("", false), ("a b", false)]
    {
        let body = format!("rule go() = {{ }}\n@bin(\"{name}\")\napp Tally(rules: [go]);");
        let p = shell_app("executable", "executable = bin.name", &body);
        assert_eq!(of(&p).is_ok(), fine, "{name:?}");
    }
}
