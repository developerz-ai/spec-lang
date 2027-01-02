//! Which runtimes an app gets, and what is refused, on libraries written here.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

mod support;

use spec_lang_diag::Diag;
use spec_lang_emit::gate;
use spec_lang_emit::library::{Forgets, Manual, Runtimes};
use spec_lang_emit::model::{AppModel, Journal, Needs, Waits};
use spec_lang_emit::project::location;
use spec_lang_emit::stand_ins;
use std::fs;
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
    let paths =
        |into: &str| r.runner.files(into, Needs::default()).unwrap().into_iter().map(|f| f.path).collect::<Vec<_>>();
    assert_eq!(paths("lib/shell"), ["lib/shell/deep/runtime.conf", "lib/shell/main.x"]);
    assert_eq!(paths(""), ["deep/runtime.conf", "main.x"]);
}

#[test]
fn a_gate_starts_what_is_built_by_the_arguments_that_its_library_names() {
    let starts = |test: &str, conf: &str| {
        let p = shell_app(test, conf, &format!("rule go() = {{ }}\n{APP}"));
        gate::starts(&of(&p).unwrap(), "dist/tally")
    };
    let said = starts("starts", "executable = bin.name\nstarts = --help\n");
    assert!(said.contains("\ndist/tally --help >/dev/null || {") && said.contains("ends with $?"), "{said}");
    assert_eq!(starts("starts-not", "executable = bin.name\n"), "");
}

/// The app's model, as if something waited in it.
fn waiting(p: &Program, falls: bool) -> AppModel {
    let mut model = AppModel::of(&p.lir, &p.facts, p.app()).unwrap();
    model.waits =
        Some(Waits { states: Vec::new(), falls, tasks: Vec::new(), asks: Vec::new(), journal: Journal::default() });
    model
}

#[test]
fn a_shell_calls_each_command_by_its_own_name_and_in_words() {
    let conf = "executable = bin.name\ncommands = cmd\n";
    let refusals = |test: &str, body: &str| {
        let libs = directory(test, &[("shell/vocab.slg", SHELL), ("shell/real/lang/runtime.conf", conf)]);
        let app = if body.contains("rule one") { APP.replace("[go]", "[one, go]") } else { APP.into() };
        let p = program(libs, &[("m", &format!("{body}{app}"))]);
        let model = AppModel::of(&p.lir, &p.facts, p.app()).unwrap();
        let refused = of(&p).unwrap().takes(&p.lir, &p.facts, p.app(), &model).err().unwrap_or_default();
        refused.into_iter().map(|d| format!("{}: {}", d.decl.unwrap_or_default(), d.message)).collect::<Vec<_>>()
    };
    let twice = "@on(cmd(\"a\"))\nrule one() = { }\n@on(cmd(\"a\"))\nrule go() = { }\n";
    let why = "unsupported: a second rule with the command `a`, which is that of `m.one`";
    assert_eq!(refusals("twice", twice), [format!("m.go: {why}")]);
    let said = "type Size = Small | Large;
type Few = Int where self < 9;
@on(cmd(\"a\"))
rule go(few: Few, day: Date, at: Url, long: Time, size: Size = Small, by: Option[Size] = none, all: Set[Few] = Set()) = { }\n";
    assert_eq!(refusals("said", said), [""; 0]);
    let unsaid = "type P(x: Int);
type Way = To(x: Int) | Away;
@on(cmd(\"a\"))
rule go(p: P, way: Way, xs: List[Int], maybe: Option[Int], several: Set[P] = Set()) = { }\n";
    let names = ["p", "way", "xs", "maybe", "several"];
    let refused = refusals("unsaid", unsaid);
    assert_eq!(refused.len(), names.len(), "{refused:?}");
    for (r, name) in refused.iter().zip(names) {
        assert!(r.starts_with(&format!("m.go: unsupported: the parameter `{name}` of a command, a ")), "{r}");
    }
    let inner = "type P(x: Int);
@on(cmd(\"a\"))
rule inner(p: P) = { }
@on(cmd(\"b\"))
rule part(share: Float) = { }
@on(cmd(\"a\"))
rule go() = { inner(P(1)); part(0.5); }\n";
    assert_eq!(refusals("inner", inner), [""; 0], "the app does not name it: it is no command");
}

/// The one command of an app, which the rule `go` is.
fn command(test: &str, types: &str, params: &str) -> Program {
    let body = format!("{types}@on(cmd(\"a\"))\nrule go({params}) = {{ }}\n{APP}");
    shell_app(test, "executable = bin.name\ncommands = cmd\n", &body)
}

#[test]
fn what_a_shell_cannot_say_has_a_way_out() {
    let types = "type P(x: Int, on: Date);\ntype Way = To(x: Int) | Away;\n";
    for (param, way) in [
        ("p: P", "a parameter for each part has a word: `x: Int, on: Date`"),
        (
            "ps: List[P]",
            "a rule that takes one of them is a call for each, with a parameter for each part: `x: Int, on: Date`",
        ),
        ("xs: List[Int]", "a rule that takes one of them is a call for each"),
        ("way: Way", "a rule for each variant, with a parameter for each part of it, has words"),
        ("maybe: Option[Int]", "with a default it is a flag: `maybe: Option[Int] = none`"),
        ("all: Set[Int]", "with a default it is a flag: `all: Set[Int] = Set()`"),
    ] {
        let p = command("way-out", types, param);
        let refused = of(&p).unwrap().model(&p.lir, &p.facts, p.app()).expect_err(param);
        assert_eq!(refused.iter().map(|d| d.notes.as_slice()).collect::<Vec<_>>(), [[way]], "{param}");
    }
}

#[test]
fn a_wrong_word_is_told_what_a_right_one_looks_like() {
    let types = "type Price = Money[EUR] where self > 0.00EUR;
type Dear = Price where self > 10.00EUR;
type No = Int where self >= 1;
type Low = Int where self < 0;
type Odd = 1..=100 where self != 7;
type Never = Int where self * 0 == 1 and self > 10_000_000_000;
type Tag = Text where self.matches(re\"[a-z]+\");
type Late = Time where self > 1h;
type Summer = Date where self.month == 7;
type Who = Ana | Bo | ANA | Cy | Dee | Eve | Fay;
type Few = Who where self != Bo and self != Cy;
type P(x: Int);\n";
    for (param, wanted) in [
        ("x: Price", "Price, such as 2.50EUR"),
        ("x: Dear", "Dear, such as 20.00EUR"),
        ("x: Money[JPY]", "Money[JPY], such as 20JPY"),
        ("x: Decimal[1]", "Decimal[1], such as 2.5"),
        ("x: Int", "Int, such as 7"),
        ("x: No", "No, such as 7"),
        ("x: Low", "Low, such as -1"),
        ("x: 1..=20", "Int: 1 to 20"),
        ("x: 0..<20", "Int: 0 to 19"),
        ("x: Odd", "Odd, such as 1"),
        ("x: Never", "Never"),
        ("x: u8", "u8: 0 to 255"),
        ("x: Id[P]", "Id[P], such as 7"),
        ("x: Time", "Time, such as 90s"),
        ("x: Late", "Late, such as 1d"),
        ("x: Date", "Date, such as 2026-12-23"),
        ("x: Summer", "Summer"),
        ("x: Url", "Url, such as https://a.example/"),
        ("x: Bool", "Bool: true, false"),
        ("x: Text", "Text"),
        ("x: Text[1..=40]", "Text[1..=40]"),
        ("x: Tag", "Tag"),
        ("x: Who", "Who: Ana, bo, ANA, cy, dee and 2 more"),
        ("x: Few", "Few: Ana, ANA, dee, eve, fay"),
        ("x: Option[Price] = none", "Price, such as 2.50EUR"),
        ("x: Set[Few] = Set()", "Few: Ana, ANA, dee, eve, fay"),
    ] {
        let p = command("wanted", types, param);
        let model = of(&p).unwrap().model(&p.lir, &p.facts, p.app()).unwrap_or_else(|ds| panic!("{param}: {ds:?}"));
        assert_eq!(model.wanted, [("m.go".to_string(), vec![("x".to_string(), wanted.to_string())])], "{param}");
    }
}

#[test]
fn what_only_an_app_that_waits_needs_is_copied_into_none_other() {
    let conf = "executable = bin.name\nwaits = later\ncalls = ask\nstays = cmd.serve\n";
    let libs = directory(
        "later",
        &[
            ("shell/vocab.slg", SHELL),
            ("shell/real/lang/runtime.conf", conf),
            ("shell/real/lang/later/loop.x", "loop"),
            ("shell/real/lang/ask/client.x", "client"),
            ("shell/real/lang/later.x", "main"),
        ],
    );
    let body = format!("@on(cmd(\"serve\"))\nrule go() = {{ }}\n@on(cmd(\"list\"))\nrule list() = {{ }}\n{APP}");
    let p = program(libs, &[("m", &body)]);
    let r = of(&p).unwrap();
    let paths = |files: Vec<spec_lang_lir::OutFile>| files.into_iter().map(|f| f.path).collect::<Vec<_>>();
    let files = |waits: bool, calls: bool| paths(r.runner.files("lib", Needs { waits, calls }).unwrap());
    assert_eq!(files(false, false), ["lib/later.x"]);
    assert_eq!(files(true, false), ["lib/later.x", "lib/later/loop.x"]);
    assert_eq!(files(true, true), ["lib/ask/client.x", "lib/later.x", "lib/later/loop.x"]);
    assert_eq!(
        (r.runner.of_calls("mod.x"), r.runner.of_waits("mod.x")),
        ("ask/mod.x".into(), Some("later/mod.x".into()))
    );
    let taken = r.takes(&p.lir, &p.facts, p.app(), &waiting(&p, true)).expect_err("the command is the app's own");
    assert_eq!(taken.iter().map(|d| d.decl.as_deref()).collect::<Vec<_>>(), [Some("m.go")]);
    assert!(
        r.takes(&p.lir, &p.facts, p.app(), &waiting(&p, false)).is_ok(),
        "an app that does not stay has no such command"
    );
}

#[test]
fn a_runtime_that_calls_a_rule_and_ends_is_given_no_app_in_which_something_waits() {
    let conf = "executable = bin.name\n";
    let libs = directory("ends", &[("shell/vocab.slg", SHELL), ("shell/real/lang/runtime.conf", conf)]);
    let p = program(libs, &[("m", &format!("rule go() = {{ }}\n{APP}"))]);
    let refused = of(&p).unwrap().takes(&p.lir, &p.facts, p.app(), &waiting(&p, false)).expect_err("a refusal");
    let why = "unsupported: an app in which something waits, falls due or is answered once: the runtime of `shell` calls a rule and ends";
    assert_eq!(refused.iter().map(|d| (d.code, d.message.as_str())).collect::<Vec<_>>(), [("E-UNSUPPORTED", why)]);
}

#[test]
fn a_task_needs_an_app_that_keeps_its_states() {
    let conf = "executable = bin.name\nkeeps = held\nwaits = later\n";
    let app = |test: &str, note: &str| {
        let vocab = format!("{SHELL}@allows(app)\nnote held(at: Text);\n");
        let libs = directory(test, &[("shell/vocab.slg", &vocab), ("shell/real/lang/runtime.conf", conf)]);
        let body =
            "state n: Int = 0;\nrule one() = { n = 1; }\ntask work() = { one(); }\nrule go() = { work.start(); }\n";
        program(libs, &[("m", &format!("{body}{note}{APP}"))])
    };
    let asked = |p: &Program| {
        let model = AppModel::of(&p.lir, &p.facts, p.app()).unwrap();
        assert!(model.waits.is_some(), "a run waits");
        of(p).unwrap().takes(&p.lir, &p.facts, p.app(), &model)
    };
    let lost = asked(&app("unkept", "")).expect_err("a kill would lose the journal");
    assert_eq!(lost.iter().map(|d| d.decl.as_deref()).collect::<Vec<_>>(), [Some("m.work")]);
    assert!(asked(&app("kept", "@held(\"here\")\n")).is_ok());
}

/// The states that a rule of the app writes, itself or by one it calls; not one that is only read, nor one that only a
/// rule beside the app writes.
#[test]
fn an_app_without_its_note_forgets_what_it_writes() {
    let app = |test: &str, keeps: &str, note: &str| {
        let vocab = format!("{SHELL}@allows(app)\nnote held(at: Text);\n");
        let conf = format!("executable = bin.name\n{keeps}");
        let libs = directory(test, &[("shell/vocab.slg", &vocab), ("shell/real/lang/runtime.conf", &conf)]);
        let body = "state n: Int = 0;\nstate most: Int = 9;\nstate seen: Int = 0;\nrule one() = { n = most; }
rule beside() = { seen = 1; }\nrule go() = { one(); }\n";
        program(libs, &[("m", &format!("{body}{note}{APP}"))])
    };
    let asked = |p: &Program| Manual::of(&p.lir, p.app(), "lang").forgets;
    let keeps = "keeps = held(\"{bin}.json\")\n";
    let gone = Forgets { states: vec!["m.n".into()], kept_by: "@held(\"tally.json\")".into() };
    assert_eq!(asked(&app("forgets", keeps, "")), Some(gone));
    assert_eq!(asked(&app("remembers", keeps, "@held(\"here\")\n")), None);
    assert_eq!(asked(&app("in-a-pipe", "", "")), None, "its library has no note for that");
}

#[test]
fn a_call_to_the_outside_needs_a_runtime_that_makes_it() {
    let far = "@uses(far.call)\nhandler far {\n  @uses(far.call)\n  task ask(n: Int) -> Int;\n}\n";
    let vocab = format!("{SHELL}@allows(app)\nnote held(at: Text);\n");
    let asked = |test: &str, conf: &str| {
        let runner = "executable = bin.name\nkeeps = held\nwaits = later\n";
        let files = [
            ("shell/vocab.slg", vocab.as_str()),
            ("shell/real/lang/runtime.conf", runner),
            ("far/vocab.slg", far),
            ("far/real/lang/runtime.conf", conf),
        ];
        let body = "use far;\nstate n: Int = 0;\nrule add(by: Int) = { n = n + by; }
task work() = { let got = far.ask(n); add(got); }\nrule go() = { work.start(); }\n@held(\"here\")\n";
        let p = program(directory(test, &files), &[("m", &format!("{body}{APP}"))]);
        let model = AppModel::of(&p.lir, &p.facts, p.app()).unwrap();
        of(&p).unwrap().takes(&p.lir, &p.facts, p.app(), &model)
    };
    let silent = asked("unserved", "module = far\n").expect_err("nobody makes the call");
    let why = "unsupported: `far.ask` in an app: the runtime of `far` makes no call to the outside";
    assert_eq!(silent.iter().map(|d| d.message.as_str()).collect::<Vec<_>>(), [why]);
    assert!(asked("served", "module = far\nserves = far\n").is_ok());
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
fn an_executable_is_a_plain_file_name_and_its_variables_can_be_set_in_a_shell() {
    let named = |note: &str| {
        let body = format!("@on(cmd(\"go\"))\nrule go() = {{ }}\n{note}app Tally2Marks(rules: [go]);");
        of(&shell_app("executable", "executable = bin.name", &body)).map(|r| (r.executable.clone(), r.variables()))
    };
    for (name, variables) in
        [("a-b_2.x", "A_B_2_X"), ("7-up", "_7_UP"), ("7", "_7"), ("_", "_"), ("self", "SELF"), ("Todo.app", "TODO_APP")]
    {
        let got = named(&format!("@bin(\"{name}\")\n")).unwrap();
        assert_eq!(got, (name.to_string(), variables.to_string()));
    }
    let got = named("").unwrap();
    assert_eq!(got, ("tally2-marks".to_string(), "TALLY2_MARKS".to_string()), "no `bin` note: the app's name");
    for name in ["../up", "..", ".a", "-rf", "", "a b", "é"] {
        assert!(named(&format!("@bin(\"{name}\")\n")).is_err(), "{name:?}");
    }
}

/// What a build takes of a runtime beside its files: what `runtime.conf` says, and what may be run.
#[cfg(unix)]
#[test]
fn a_library_of_ones_own_differs_by_its_configuration_and_by_what_can_be_run() {
    use std::os::unix::fs::PermissionsExt;
    let libs = directory("stand_ins", &[("shell/vocab.slg", SHELL)]);
    let own = libs.join("cli");
    support::copy(&support::libs().join("cli"), &own);
    let p = program(libs, &[("m", "use cli;\n@on(cli(\"go\"))\nrule go() = { }\napp A(rules: [go]);")]);
    let named = || stand_ins(&p.lir, "rust").into_iter().map(|s| s.name).collect::<Vec<_>>();
    assert!(named().is_empty(), "a copy is none");

    let conf = own.join("real/rust/runtime.conf");
    let text = fs::read_to_string(&conf).unwrap();
    fs::write(&conf, format!("{text}# another\n")).unwrap();
    assert_eq!(named(), ["cli"]);
    fs::write(&conf, text).unwrap();
    assert!(named().is_empty());

    let file = own.join("real/rust/mod.rs");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(named(), ["cli"]);
}
