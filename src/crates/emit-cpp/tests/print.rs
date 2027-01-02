//! What is printed: the two POCs and small programs, file by file. What the printed code does is judged by
//! `src/bin/corpus` and `tests/agree.rs`. They need `clang-format`, as the printer does.

#![allow(clippy::panic, clippy::expect_used)]

use spec_lang_diag::Diag;
use spec_lang_emit_cpp::PRINTER;
use spec_lang_ir::{LibPath, Mentions};
use spec_lang_lir::{Keeps, Lir, OutFile, Printer, TestsMode};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, mpsc};
use std::time::Duration;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn lowered(program: Result<spec_lang_ir::Program, spec_lang_ir::LoadFailure>) -> Lir {
    let program = program.unwrap_or_else(|f| panic!("{}", f.render()));
    let program = spec_lang_check::check(program).unwrap_or_else(|f| panic!("{:?}", f.errors));
    spec_lang_lir::lower(&program).unwrap_or_else(|ds| panic!("{ds:?}"))
}

fn project(path: &str) -> Lir {
    lowered(spec_lang_ir::load_project(&repo().join(path)))
}

/// One module, `m`, over the repository's libraries.
fn module(text: &str) -> Lir {
    modules(&[("m", text)])
}

fn modules(all: &[(&str, &str)]) -> Lir {
    let libs = LibPath { dirs: vec![repo().join("libs")], ..LibPath::default() };
    let sources = all.iter().map(|(name, text)| (name.to_string(), format!("spec/{name}.slg"), text.to_string()));
    lowered(spec_lang_ir::load_sources_with(sources.collect(), &libs))
}

fn text<'a>(files: &'a [OutFile], path: &str) -> &'a str {
    let file = files.iter().find(|f| f.path == path).unwrap_or_else(|| panic!("no {path} among the printed files"));
    std::str::from_utf8(&file.bytes).unwrap_or_else(|_| panic!("{path} is not UTF-8"))
}

fn printed(result: Result<Vec<OutFile>, Vec<Diag>>) -> Vec<OutFile> {
    result.unwrap_or_else(|ds| panic!("the printer refused: {:?}", ds.iter().map(|d| &d.message).collect::<Vec<_>>()))
}

/// A claim that asks each item is a condition with a lambda, whose parameter the printer marks until it knows whether
/// anything reads it. A claim of a type stands in no body that would settle the mark.
#[test]
fn a_claim_leaves_no_mark_of_the_printer() {
    let program = r#"
use cli;

type Few = List[Text] where self.size <= 3 and self.all(it.size > 0);
type Row(names: Few, ones: List[Int] where self.any(it == 1));
type Kind = Many(of: List[Int] where self.all(it > 0)) | Nothing;

state rows: List[Row];

@uses(rows.write)
rule add(names: Few, ones: List[Int] where self.any(it == 1)) = {
  rows.push(Row(names, ones));
}

@on(cli("add"))
@uses(rows.write)
pub rule add_one(name: Text[1..=9]) = {
  add([name], [1]);
}

test drawn(row: Row, kind: Kind, few: Few) = { assert row.names.size <= 3 and few.size <= 3 and kind == kind; }

@target(cpp)
@bin("rows")
app Rows(rules: [add_one]);
"#;
    let lir = module(program);
    let files = [PRINTER.tests(&lir, &TestsMode::default()), PRINTER.app(&lir, "Rows")].map(printed).concat();
    for file in files {
        let left = file.bytes.iter().find(|b| b.is_ascii_control() && !b.is_ascii_whitespace());
        assert_eq!(left, None, "{}: {}", file.path, String::from_utf8_lossy(&file.bytes));
    }
}

/// The lines of the declaration that starts under `// <what> m.<name>`, up to a line that ends it.
fn body<'a>(source: &'a str, what: &str) -> &'a str {
    let (_, rest) = source.split_once(&format!("// {what} (")).unwrap_or_else(|| panic!("no {what}: {source}"));
    rest.split_once("\n}\n").map_or(rest, |(body, _)| body)
}

#[test]
fn a_project_is_the_same_bytes_twice() {
    let lir = project("pocs/todo-app/src");
    assert_eq!(
        printed(PRINTER.tests(&lir, &TestsMode::default())),
        printed(PRINTER.tests(&lir, &TestsMode::default()))
    );
    assert_eq!(printed(PRINTER.app(&lir, "TodoCpp")), printed(PRINTER.app(&lir, "TodoCpp")));
}

/// Every C++ file under a directory.
fn cpp_files(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let path = entry.expect("a directory entry").path();
        if path.is_dir() {
            cpp_files(&path, found);
        } else if path.extension().is_some_and(|e| e == "cpp" || e == "hpp") {
            found.push(path);
        }
    }
}

/// A header is read once by a macro of its own, whatever the compiler thinks of its bytes: `#pragma once` fails in GCC
/// when ccache answers with a precompiled header whose text had another comment.
#[test]
fn every_header_has_a_guard_of_its_own() {
    let one = |name: &str| format!("pub fn {name}(n: Int) -> Int = n;\n");
    let [a, b, c] = ["one", "two", "three"].map(one);
    let alike = [("a.b", a.as_str()), ("a_b", b.as_str()), ("A_b", c.as_str())];
    let mode = TestsMode::default();
    for files in [
        printed(PRINTER.tests(&modules(&alike), &mode)),
        // Every part of the runtime.
        printed(PRINTER.batch(&[("one", &module("rule a() = {}\n"))])),
        printed(PRINTER.app(&project("pocs/todo-app/src"), "TodoCpp")),
        printed(PRINTER.app(&project("pocs/platformer/src"), "SkyhopCpp")),
        printed(PRINTER.app(&project("src/corpus/app-remind"), "RemindCpp")),
    ] {
        let mut guards = BTreeMap::new();
        for file in files.iter().filter(|f| f.path.ends_with(".hpp")) {
            let text = text(&files, &file.path);
            let code: Vec<&str> = text.lines().skip_while(|l| l.starts_with("//")).collect();
            let guard = code[0].strip_prefix("#ifndef ").unwrap_or_else(|| panic!("{}: {}", file.path, code[0]));
            assert_eq!(code[1], format!("#define {guard}"), "{}", file.path);
            assert_eq!(code.last().copied(), Some(format!("#endif  // {guard}").as_str()), "{}", file.path);
            assert_eq!(guards.insert(guard.to_string(), &file.path), None, "{guard} guards two headers");
        }
        assert!(guards.len() > 10, "{guards:?}");
    }
}

/// A lambda refers to the locals around it only where a helper calls it and forgets it. Kept, it would read them when they
/// are gone, and may well read what was there: the answers of a program do not show it.
#[test]
fn a_function_that_is_kept_has_copies_of_its_locals() {
    let program = r#"
fn twice(f: Int -> Int) -> (Int -> Int) = x => f(f(x));
fn given_back(n: Int) -> (Int -> Int) = { let m = n * 2; return twice(x => x + m); }
fn in_a_list(n: Int) -> List[Int -> Int] = {
  var fs: List[Int -> Int] = [];
  let m = n * 2;
  fs.push(x => x + m);
  return fs;
}
fn in_an_option(n: Int) -> Option[Int -> Int] = { let m = n * 2; return Some(x => x + m); }
fn only_called(xs: List[Int], n: Int) -> List[Int] = { let m = n * 2; return xs.map(x => x + m); }
"#;
    let files = printed(PRINTER.tests(&module(program), &TestsMode::default()));
    let source = text(&files, "src/m.cpp");
    for kept in ["given_back", "in_a_list", "in_an_option"] {
        let body = body(source, &format!("fn m.{kept}"));
        assert!(body.contains("[=](rt::Int x)") && !body.contains("[&]"), "{body}");
    }
    assert!(body(source, "fn m.only_called").contains("[&](rt::Int x)"), "{source}");
}

/// What a handler was told is a member of its object: `[=]` would copy `this`, not the member.
#[test]
fn a_function_that_is_kept_has_copies_of_the_members_it_reads() {
    let program = r#"
fn lends(n: Int, f: Int -> Int) -> Int = f(n);
handler scale {
  fn kept(n: Int) -> Int;
  fn in_another(ns: List[Int]) -> List[Int];
  fn only_called(ns: List[Int]) -> List[Int];
  fn of_no_member(n: Int) -> Int;
}
handler Told(by: Int = 3, more: Int = 4) = {
  scale.kept(n) -> lends(n, f: x => x * by + more);
  scale.in_another(ns) -> ns.map(n => (x => x * by + n)).map(f => f(1));
  scale.only_called(ns) -> ns.map(x => x * by);
  scale.of_no_member(n) -> lends(n, f: x => x + n);
}
rule asks(n: Int) -> Int = {
  return scale.kept(n);
}
"#;
    let files = printed(PRINTER.tests(&module(program), &TestsMode::default()));
    let source = text(&files, "src/program/machine.cpp");
    let arm = |name: &str| {
        let (_, rest) = source.split_once(&format!(" Told::{name}(")).unwrap_or_else(|| panic!("no {name}: {source}"));
        rest.split_once("\n}\n").map_or(rest, |(arm, _)| arm)
    };
    assert!(arm("kept").contains("[=, by_ = by_, more_ = more_](rt::Int x)"), "{source}");
    let in_another = arm("in_another");
    assert!(in_another.contains("[&](rt::Int n)") && in_another.contains("[=, by_ = by_](rt::Int x)"), "{source}");
    assert!(arm("only_called").contains("[&](rt::Int x)"), "{source}");
    assert!(arm("of_no_member").contains("[=](rt::Int x)"), "{source}");
}

/// The runtime and the libraries go into a project as they are written, and the gate of a printed project asks
/// `clang-format` about every file.
#[test]
fn what_a_project_carries_unchanged_has_its_format() {
    let files = printed(PRINTER.tests(&module("rule a() = {}\n"), &TestsMode::default()));
    let style = Path::new(env!("CARGO_TARGET_TMPDIR")).join("emit-cpp.clang-format");
    std::fs::write(&style, text(&files, ".clang-format")).expect("write");
    let mut carried = Vec::new();
    cpp_files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("runtime"), &mut carried);
    for library in std::fs::read_dir(repo().join("libs")).expect("the libraries") {
        let real = library.expect("a directory entry").path().join("real/cpp");
        if real.is_dir() {
            cpp_files(&real, &mut carried);
        }
    }
    assert!(!carried.is_empty());
    let mut format = std::process::Command::new("clang-format");
    format.arg(format!("--style=file:{}", style.display())).args(["--dry-run", "--Werror"]).args(&carried);
    let out = format.output().expect("clang-format");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}

/// The formatter takes `"USD"` in the type a lambda gives for the end of that lambda, and its brace for the namespace's.
const MONEY_OF_A_LAMBDA: &str = "\
state total: Int = 0;
rule prices(n: Int) -> Int = {
  let priced = h => {
    total = (if h then n else total);
    return [12.50USD, 3.99USD] + [12.50USD];
  };
  if n * 6 == total * 7 { total = total + priced(true).size; }
  return total;
}
";

/// Its first pass breaks `{ return false; }` for the width, and the second one joins it.
const A_LAMBDA_THAT_FITS: &str = "\
type Point(at: Float);
fn lends[A, B](x: A, f: A -> B) -> B = f(x);
fn all_of(ps: List[Point]) -> List[Point] = ps;
fn nearest(by: Map[Int, Point], is_first: Bool) -> Point = {
  var found = (if lends(is_first, f: h => h)
    then (all_of([Point(-2.25), Point(-6.25)]).find(Point(_) => false) else Point(0.5))
    else (by[-6] else Point(-12.5)));
  if by.size > 3 { found = Point(1.0); }
  return found;
}
";

#[test]
fn what_is_printed_is_laid_out_as_the_gate_of_a_project_asks() {
    for (name, source) in [("money", MONEY_OF_A_LAMBDA), ("fits", A_LAMBDA_THAT_FITS)] {
        let files = printed(PRINTER.tests(&module(source), &TestsMode::default()));
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("emit-cpp-laid-{name}"));
        std::fs::create_dir_all(&dir).expect("a folder");
        for (path, to) in [(".clang-format", ".clang-format"), ("src/m.cpp", "m.cpp")] {
            std::fs::write(dir.join(to), text(&files, path)).expect("write");
        }
        let mut format = std::process::Command::new("clang-format");
        let out = format.args(["--dry-run", "--Werror", "m.cpp"]).current_dir(&dir).output().expect("clang-format");
        assert!(out.status.success(), "{name}: {}", String::from_utf8_lossy(&out.stderr));
    }
}

/// What the formatter gave, and how often it was asked for something new.
#[derive(Default)]
struct Texts(Mutex<Kept>);

#[derive(Default)]
struct Kept {
    texts: BTreeMap<Vec<Vec<u8>>, String>,
    new: usize,
}

impl Keeps for Texts {
    fn known(&self, from: &[&[u8]]) -> Option<String> {
        let from: Vec<Vec<u8>> = from.iter().map(|part| part.to_vec()).collect();
        self.0.lock().expect("a lock").texts.get(&from).cloned()
    }

    fn keep(&self, from: &[&[u8]], text: &str) {
        let mut kept = self.0.lock().expect("a lock");
        kept.texts.insert(from.iter().map(|part| part.to_vec()).collect(), text.to_string());
        kept.new += 1;
    }
}

/// A program with one body another: only the units that say it go through the formatter again, and what is printed is
/// what a printer without a memory prints.
#[test]
fn a_unit_that_is_as_it_was_is_not_formatted_again() {
    let texts = Texts::default();
    let kept = || texts.0.lock().expect("a lock").new;
    let keeping = PRINTER.keeping(&texts).expect("a printer that asks another tool");
    let print = |body: &str| {
        let lir =
            module(&format!("fn twice(n: Int) -> Int = {body};\n@cases(2 -> 4)\nfn all(n: Int) -> Int = twice(n);"));
        let files = printed(keeping.tests(&lir, &TestsMode::default()));
        assert_eq!(files, printed(PRINTER.tests(&lir, &TestsMode::default())), "{body}");
    };
    print("n * 2");
    let all = kept();
    assert!(all > 2, "{all} units");
    print("n * 2");
    assert_eq!(kept(), all);
    print("n + n");
    let new = kept() - all;
    assert!((1..all).contains(&new), "{new} of {all} units are new");
}

#[test]
fn every_check_is_run_by_its_name() {
    let lir = project("pocs/todo-app/src");
    let files = printed(PRINTER.tests(&lir, &TestsMode::default()));
    assert!(files.iter().any(|f| f.path == "bin/test" && f.executable));
    let checks = text(&files, "tests/checks.cpp");
    for check in &lir.checks {
        assert!(checks.contains(&format!("\"{}\"", check.name)), "{} is not run", check.name);
    }
}

#[test]
fn every_file_names_what_it_comes_from_and_no_path_of_this_machine() {
    let files = printed(PRINTER.app(&project("pocs/todo-app/src"), "TodoCpp"));
    let board = text(&files, "src/todo/board.cpp");
    assert!(board.starts_with("// Generated by spec-lang build from module todo.board (todo/board.slg)."));
    assert!(board.contains("// rule todo.board.add (todo/board.slg:21)"));
    // A module named like a C function (`access`, `time`) must not meet it at global scope.
    assert!(board.contains("namespace slg_program::todo::board {"));
    assert!(board.contains("// @on(cli(\"add\"))"));
    let here = repo().canonicalize().expect("the checkout").to_string_lossy().into_owned();
    for file in &files {
        let text = String::from_utf8_lossy(&file.bytes);
        assert!(!text.contains(&here), "{} holds a path of this machine", file.path);
        if (file.path.ends_with(".cpp") || file.path.ends_with(".hpp")) && !file.path.starts_with("lib/") {
            assert!(text.starts_with("// "), "{} starts with no comment", file.path);
        }
    }
}

#[test]
fn a_declaration_of_a_library_is_named_by_the_librarys_file() {
    let lir = module("use raylib;\nfn red(n: Int) -> raylib.Color = raylib.Color(n, g: 0, b: 0);\n");
    let files = printed(PRINTER.tests(&lir, &TestsMode::default()));
    let header = text(&files, "include/raylib.hpp");
    assert!(header.contains("// type raylib.Color (raylib/contract.slg:7)"), "{header}");
}

#[test]
fn provenance_points_at_the_declarations() {
    let files = printed(PRINTER.tests(&project("pocs/todo-app/src"), &TestsMode::default()));
    let spans = text(&files, "provenance.json");
    let add = spans
        .lines()
        .find(|l| l.contains("\"decl\":\"todo.board.add\"") && l.contains("src/todo/board.cpp"))
        .unwrap_or_else(|| panic!("no span of the rule in {spans}"));
    let number = |name: &str| -> usize {
        let (_, rest) = add.split_once(&format!("\"{name}\":")).expect("a line number");
        rest.split_once(',').expect("a comma").0.parse().expect("a number")
    };
    let lines: Vec<&str> = text(&files, "src/todo/board.cpp").lines().collect();
    let of_add = &lines[number("start") - 1..number("end")];
    assert!(of_add.iter().any(|l| l.contains("// rule todo.board.add (todo/board.slg:21)")), "{of_add:#?}");
    assert_eq!(of_add.last(), Some(&"}"), "{of_add:#?}");
}

#[test]
fn an_app_carries_the_runtimes_its_libraries_name() {
    let files = printed(PRINTER.app(&project("pocs/todo-app/src"), "TodoCpp"));
    let cmake = text(&files, "CMakeLists.txt");
    assert!(cmake.contains("include(lib/cli/runtime.cmake)"), "{cmake}");
    assert!(cmake.contains("OUTPUT_NAME \"todo\""), "{cmake}");
    assert!(text(&files, "src/main.cpp").contains("lib::cli::main(program::app(), argc, argv)"));
    assert!(files.iter().any(|f| f.path == "lib/cli/run.cpp"));
    assert!(!files.iter().any(|f| f.path.starts_with("lib/game/") || f.path.starts_with("lib/raylib/")));
    assert!(files.iter().all(|f| !f.path.ends_with("runtime.conf")));
}

/// A library may hand back a word that is none, and the app stops as it does at any other wrong shape.
#[test]
fn a_date_that_a_library_gives_is_looked_at() {
    let files = printed(PRINTER.app(&project("src/corpus/app-visits"), "VisitsCpp"));
    let data = text(&files, "include/program/data.hpp");
    assert!(data.contains("if (!read) mismatch(\"a Date\");"), "{data}");
}

#[test]
fn a_game_binds_its_foreign_declarations_to_their_library() {
    let files = printed(PRINTER.app(&project("pocs/platformer/src"), "SkyhopCpp"));
    assert!(text(&files, "src/main.cpp").contains("lib::game::main(program::app(), argc, argv)"));
    assert!(text(&files, "src/program/foreign_real.cpp").contains("lib::raylib::DrawCube(box, color)"));
    // The test build links no library: a check that reaches a foreign body is blocked.
    let blocked = text(&files, "src/program/foreign_blocked.cpp");
    assert!(blocked.contains("rt::foreign(\"hop.screen.draw_cube\", \"foreign c \\\"raylib#DrawCube\\\"\")"));
    for library in ["game", "cli", "raylib"] {
        assert!(files.iter().any(|f| f.path == format!("lib/{library}/runtime.cmake")), "no runtime of {library}");
    }
}

#[test]
fn an_app_that_cannot_be_bound_is_refused() {
    let lir = project("pocs/todo-app/src");
    assert!(PRINTER.app(&lir, "NoSuchApp").is_err());
    // A symbol that names no library has nothing to run it.
    let lir = module(
        "use cli;\nfn inc(x: Int) -> Int = foreign c \"inc\";\nrule go(n: Int) -> Int = inc(n);\n@bin(\"up\")\napp Up(rules: [go]);\n",
    );
    let refused = PRINTER.app(&lir, "Up").expect_err("a refusal");
    assert!(refused.iter().any(|d| d.code == "E-UNSUPPORTED" && d.message.contains("inc")), "{refused:?}");
}

/// A library that makes a call to the outside says where: the manifest names it.
#[test]
fn a_call_that_a_library_makes_nowhere_is_refused() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("emit-cpp/libs");
    let far = dir.join("far/real/cpp");
    std::fs::create_dir_all(&far).expect("mkdir");
    let vocab = "@uses(far.call)\nhandler far {\n  @uses(far.call)\n  task ask(n: Int) -> Int;\n}\n";
    std::fs::write(dir.join("far/vocab.slg"), vocab).expect("write");
    let program = "use cli;\nuse far;\nstate n: Int = 0;\nrule add(by: Int) = { n = n + by; }
task work() = { let got = far.ask(1); add(got); }\n@on(cli(\"go\"))\nrule go() = { work.start(); }
@bin(\"up\")\n@store(file(\".up.json\"))\n@target(cpp)\napp Up(rules: [go]);\n";
    let refused = |conf: &str| {
        std::fs::write(far.join("runtime.conf"), conf).expect("write");
        let libs = LibPath { dirs: vec![repo().join("libs"), dir.clone()], ..LibPath::default() };
        let sources = vec![("m".to_string(), "spec/m.slg".to_string(), program.to_string())];
        let refused =
            PRINTER.app(&lowered(spec_lang_ir::load_sources_with(sources, &libs)), "Up").expect_err("a refusal");
        refused.into_iter().map(|d| d.message).collect::<Vec<_>>()
    };
    let why = |key: &str| format!("unsupported: app Up: `{key}` is missing in the runtime.conf of `far` for cpp");
    assert_eq!(refused("serves = far\nmodule = lib::far\n"), [why("entry")]);
    assert_eq!(refused("serves = far\nentry = far.hpp\n"), [why("module")]);
}

#[test]
fn an_escape_in_a_note_is_read_once() {
    let lir = module(
        "use cli;\n@why(\"says \\\"hi\\\" and \\\\n\")\n@on(cli(\"go\"))\npub rule go() -> () = { }\n@bin(\"say\")\napp Say(rules: [go]);\n",
    );
    let files = printed(PRINTER.app(&lir, "Say"));
    let manifest = text(&files, "src/program/manifest.cpp");
    assert!(manifest.contains(r#".why = "says \"hi\" and \\n""#), "{manifest}");
}

/// Rules that write with and without saying so, and one that only reads.
const WRITES: &str = "use cli;
state n: Int = 0;
rule quiet() -> () = { n = n + 1; }
rule through() -> () = { quiet(); }
@uses(n.read)
rule look() -> Int = n;
@bin(\"count\")
app Count(rules: [quiet, through, look]);
";

#[test]
fn a_rule_writes_when_a_call_of_it_does() {
    let files = printed(PRINTER.app(&module(WRITES), "Count"));
    let manifest = text(&files, "src/program/manifest.cpp");
    for (rule, writes) in [("quiet", true), ("through", true), ("look", false)] {
        let (_, entry) = manifest.split_once(&format!(".qualified = \"m.{rule}\"")).expect("the rule");
        let (_, said) = entry.split_once(".writes = ").expect("whether it writes");
        assert!(said.starts_with(&writes.to_string()), "{rule}: {}", said.lines().next().unwrap_or(""));
    }
}

#[test]
fn only_a_rule_that_can_leave_a_write_behind_is_undone() {
    let lir = module(
        "state n: Int = 0;\nstate m: Map[Int, Int];
rule safe() -> () = { n = 3; }
rule risky(k: Int) -> () = { n = 3; m[k] = m[k + 1]; }
rule look() -> Int = m[1];
",
    );
    let files = printed(PRINTER.tests(&lir, &TestsMode::default()));
    let source = text(&files, "src/m.cpp");
    assert!(body(source, "rule m.risky").contains(".atomic();"), "{source}");
    assert!(!body(source, "rule m.safe").contains(".atomic();"), "{source}");
    assert!(!body(source, "rule m.look").contains(".atomic();"), "{source}");
}

#[test]
fn a_batch_shares_bytes_that_do_not_depend_on_its_programs() {
    let one = project("src/corpus/f01-records");
    let two = project("pocs/todo-app/src");
    let shared = |programs: &[(&str, &Lir)]| -> Vec<OutFile> {
        let own = |f: &OutFile| programs.iter().any(|(name, _)| f.path.starts_with(&format!("{name}/")));
        let mut files = printed(PRINTER.batch(programs));
        assert!(programs.iter().all(|(name, _)| files.iter().any(|f| f.path.starts_with(&format!("{name}/")))));
        files.retain(|f| !own(f));
        files
    };
    let alone = shared(&[("a", &one)]);
    assert!(alone.iter().any(|f| f.path == "bin/build" && f.executable));
    assert!(alone.iter().any(|f| f.path == "bin/test" && f.executable));
    assert_eq!(alone, shared(&[("b", &two), ("a", &one)]));
}

/// Printing, layout included, is about linear in how deep a program nests: twice the work for each level, in a walk of
/// the printer's or in `clang-format`, would not end here. It takes a second or two; the limit is for a busy machine.
#[test]
fn what_is_nested_a_hundred_deep_prints() {
    let nested =
        |start: &str, level: &dyn Fn(usize, String) -> String| (0..100).fold(start.to_string(), |s, i| level(i, s));
    let lambdas = nested("n", &|i, s| format!("[n].map(x{i} => {{ let a{i} = x{i}; return {s}; }}).sum()"));
    // The second arm tests after it binds, so the match is no `if / else if`.
    let matches =
        nested("t = 1;", &|i, s| format!("match pair(n) {{ Neither => {{ {s} }} Both(v{i}, 1) => {{ }} _ => {{ }} }}"));
    let programs = [
        format!("fn deep(n: Int) -> Int = {lambdas};\n"),
        format!(
            "type Pair = Both(a: Int, b: Int) | Neither;\nfn pair(n: Int) -> Pair = if n > 0 then Both(n, b: 1) else Neither;\nfn deep(n: Int) -> Int = {{ var t = 0; {matches} return t; }}\n"
        ),
    ];
    for program in programs {
        let (done, printed_in_time) = mpsc::channel();
        // A stack as deep as the command line gives a printer.
        let print = move || {
            let files = printed(PRINTER.tests(&module(&program), &TestsMode::default()));
            // Nobody listens once the time is up.
            let _ = done.send(text(&files, "src/m.cpp").len());
        };
        std::thread::Builder::new().stack_size(512 << 20).spawn(print).expect("a thread");
        let size = printed_in_time.recv_timeout(Duration::from_secs(240)).expect("printed within minutes");
        assert!(size > 5_000, "{size} bytes");
    }
}

/// A project carries, includes and builds the parts of the runtime its values are made of, and no other.
#[test]
fn a_program_pays_for_the_values_it_uses() {
    use spec_lang_lir::build::{self, func, int, local, param, prim};
    use spec_lang_lir::{DTy, LTy, Prim};
    let two = |name: &str, op: Prim, ty: LTy, check: DTy| {
        let params = vec![param("a", ty.clone(), check.clone()), param("b", ty.clone(), check)];
        func(name, params, prim(op, vec![local("a", ty.clone()), local("b", ty.clone())], ty))
    };
    let runtime = |files: &[OutFile]| {
        let own = files.iter().filter_map(|f| f.path.strip_prefix("include/rt/")?.strip_suffix(".hpp"));
        own.map(str::to_string).collect::<Vec<_>>()
    };
    let tests = |lir: &Lir| printed(PRINTER.tests(lir, &TestsMode::default()));

    let mut later = two("later", Prim::IntAdd, LTy::Time, DTy::Time);
    later.params[1].default = Some(int(90_000_000_000, LTy::Time));
    let times = tests(&build::lir(vec![later], Vec::new()));
    let header = text(&times, "include/m.hpp");
    assert!(header.contains("#include \"rt/time.hpp\""), "{header}");
    assert!(header.contains("rt::Time later(rt::Time a, rt::Time b = 90_s);"), "{header}");
    assert!(body(text(&times, "src/m.cpp"), "fn m.later").contains("return a + b;"));
    let plain = tests(&build::lir(vec![two("sum", Prim::IntAdd, LTy::Int, DTy::Int)], Vec::new()));
    let more: Vec<String> = runtime(&times).into_iter().filter(|f| !runtime(&plain).contains(f)).collect();
    assert_eq!(more, ["time"]);

    // A product and a sum of a Float stay two operations on every machine.
    let floats = tests(&build::lir(vec![two("sum", Prim::FloatAdd, LTy::Float, DTy::Float)], Vec::new()));
    let more: Vec<String> = runtime(&floats).into_iter().filter(|f| !runtime(&plain).contains(f)).collect();
    assert_eq!(more, ["float", "rounding", "wide"]);
    assert!(text(&floats, "CMakeLists.txt").contains("-ffp-contract=off"));
    assert!(!text(&plain, "CMakeLists.txt").contains("-ffp-contract"));
}

/// A property that draws a value of `check`, and nothing else.
fn property(ty: spec_lang_lir::LTy, check: spec_lang_lir::DTy) -> spec_lang_lir::Lir {
    use spec_lang_lir::build::{self, info, param};
    use spec_lang_lir::node::Block;
    use spec_lang_lir::program::Test;
    use spec_lang_lir::{Check, CheckKind, CheckWhat, LTy};
    let mut lir = build::lir(Vec::new(), Vec::new());
    let info = info("later");
    let body = Block { stmts: Vec::new(), ty: LTy::Unit, span: info.span };
    let test = Test {
        info,
        params: vec![param("t", ty, check)],
        result: LTy::Unit,
        result_check: None,
        given: Vec::new(),
        mentions: Mentions::default(),
        body,
    };
    lir.tests.push(test);
    let what = CheckWhat::Property(spec_lang_ir::TestId(0));
    let name = "m.later".to_string();
    lir.checks.push(Check { decl: name.clone(), name, module: "m".into(), kind: CheckKind::Property, what });
    lir
}

/// A type of values the runner has no draw for is refused at the declaration that asks for one, wherever it stands.
#[test]
fn a_check_that_draws_what_the_runner_cannot_is_refused_by_name() {
    use spec_lang_lir::{DTy, LTy};
    let lir = property(LTy::option(LTy::Regex), DTy::Option(Box::new(DTy::Regex)));
    let refused = PRINTER.tests(&lir, &TestsMode::default()).expect_err("no draw for a pattern");
    let said: Vec<_> = refused.iter().map(|d| (d.code, d.message.as_str(), d.decl.as_deref())).collect();
    assert_eq!(
        said,
        [("E-UNSUPPORTED", "unsupported: the C++ printer does not print a generated Regex", Some("m.later"))]
    );
}

/// The engine hands an empty set of numbers on as an empty set of texts; here the two have different types.
#[test]
fn a_planned_law_whose_task_takes_another_collection_is_refused_by_name() {
    let of = |names: &str| {
        module(&format!(
            "@why(\"another machine\")\n@uses(bank.write)\nhandler bank {{\n  @uses(bank.write)\n  @fails(Unreachable)\n  \
             task charge(orders: Set[Int]);\n}}\n@why(\"hears nothing\")\nhandler Deaf() = {{ bank.charge(_) -> (); }}\n\
             @retry(2, backoff: 1s, on: Unreachable)\ntask capture(orders: Set[Int]) = {{ bank.charge(orders); }}\n\
             law heard(t: Trace[capture], names: {names}) = t.steps.all(it.reply.is(Ok(_)) or names.size < 1000);\n"
        ))
    };
    printed(PRINTER.tests(&of("Set[Int]"), &TestsMode::default()));
    let refused = PRINTER.tests(&of("Set[Text]"), &TestsMode::default()).expect_err("a refusal");
    let said: Vec<_> = refused.iter().map(|d| (d.code, d.message.contains("a collection of another type"))).collect();
    assert_eq!(said, [("E-UNSUPPORTED", true)]);
}

/// A project carries the draws of the kinds of number its checks draw, and no other.
#[test]
fn a_program_pays_for_the_numbers_it_draws() {
    use spec_lang_lir::{DTy, LTy};
    let draws = |ty: LTy, check: DTy| -> Vec<String> {
        let files = printed(PRINTER.tests(&property(ty, check), &TestsMode::default()));
        let kinds = files.iter().filter_map(|f| f.path.strip_prefix("tests/rt/draw_")?.strip_suffix(".hpp"));
        kinds.map(str::to_string).collect()
    };
    assert_eq!(draws(LTy::Int, DTy::Int), Vec::<String>::new());
    assert_eq!(draws(LTy::option(LTy::Time), DTy::Option(Box::new(DTy::Time))), ["time"]);
    assert_eq!(draws(LTy::Decimal { scale: 2 }, DTy::Decimal { scale: 2 }), ["amount"]);
    assert_eq!(draws(LTy::Float, DTy::Float), ["float"]);
}

/// `boxes` prints a `Box[Thing]`, which holds what `shop` declares, and `shop` a function that gives one.
#[test]
fn modules_that_need_each_other_share_a_header() {
    let boxes = "pub type Box[T](held: T);\n";
    let shop = "use boxes;\ntype Thing(n: Int);\npub fn sold(n: Int) -> boxes.Box[Thing] = boxes.Box(Thing(n));\n";
    let files = printed(PRINTER.tests(&modules(&[("boxes", boxes), ("shop", shop)]), &TestsMode::default()));
    let [one, other] = ["include/boxes.hpp", "include/shop.hpp"].map(|path| text(&files, path));
    let (all, lent) = if one.contains("struct Thing") { (one, other) } else { (other, one) };
    let at = |what: &str| all.find(what).unwrap_or_else(|| panic!("no {what} in\n{all}"));
    assert!(at("struct Thing {") < at("struct BoxThing {") && at("struct BoxThing {") < at(" sold("));
    assert!(!all.contains("boxes.hpp") && !all.contains("shop.hpp"), "{all}");
    assert_eq!(lent.matches("#include").count(), 1, "{lent}");
}

/// Written where it is left out, the default of `steps` would be written in itself, without end.
#[test]
fn a_default_that_leaves_itself_out_is_a_function() {
    let lir = module(
        "fn steps(n: 0..=9, below: Int = if n > 0 then steps(n - 1) + 1 else 0) -> Int = below;\n\
         pub fn down(n: 0..=9) -> Int = steps(n);\nfn plain(n: Int, by: Int = 2) -> Int = n * by;\n\
         pub fn twice(n: Int) -> Int = plain(n);\n",
    );
    let files = printed(PRINTER.tests(&lir, &TestsMode::default()));
    let header = text(&files, "include/m.hpp");
    assert!(header.contains("rt::Int steps_below(rt::Int n);"), "{header}");
    assert!(header.contains("rt::Int plain(rt::Int n, rt::Int by = 2_i);"), "{header}");
    assert_eq!(text(&files, "src/m.cpp").matches("steps_below(").count(), 3);
}

/// `train.py` is no C++ name, `train_py` is another library, and a function of no library may be called like one.
#[test]
fn every_foreign_library_has_a_namespace_of_its_own() {
    let lir = module(
        "fn fit(n: Int) -> Int = foreign python \"train.py#fit\";\nfn fits(n: Int) -> Int = foreign c \"train_py#fit\";\n\
         fn train(n: Int) -> Int = foreign c \"train.py\";\npub fn all(n: Int) -> Int = fit(n) + fits(n) + train(n);\n",
    );
    let files = printed(PRINTER.tests(&lir, &TestsMode::default()));
    let header = text(&files, "include/program/foreign.hpp");
    for declared in ["namespace foreign::train_py {", "namespace foreign::train_py2 {", "rt::Int train_py3(rt::Int n);"]
    {
        assert!(header.contains(declared), "no {declared} in\n{header}");
    }
}
