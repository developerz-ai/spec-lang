//! A printed project is C++, not the C++ of one compiler: its gate builds it with `c++`, and Clang takes the same files.
//! Nothing is linked or run. Without `clang++` on the path its test says so and passes.

#![allow(clippy::panic, clippy::expect_used)]

use spec_lang_emit_cpp::PRINTER;
use spec_lang_ir::{LibPath, LoadFailure, Program};
use spec_lang_lir::Printer;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// An app of a program, written into a directory of its own; gives that and its sources.
fn written(loaded: Result<Program, LoadFailure>, app: &str) -> (PathBuf, Vec<String>) {
    let program = loaded.unwrap_or_else(|f| panic!("{}", f.render()));
    let program = spec_lang_check::check(program).unwrap_or_else(|f| panic!("{:?}", f.errors));
    let lir = spec_lang_lir::lower(&program).unwrap_or_else(|ds| panic!("{ds:?}"));
    let files = PRINTER.app(&lir, app).unwrap_or_else(|ds| panic!("{ds:?}"));
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("emit-cpp").join(app);
    for file in &files {
        let path = out.join(&file.path);
        std::fs::create_dir_all(path.parent().expect("a file is in a directory")).expect("mkdir");
        std::fs::write(&path, &file.bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    }
    (out, files.into_iter().map(|f| f.path).filter(|p| p.ends_with(".cpp")).collect())
}

/// `compiler` asked whether it takes a file of an app, every warning an error.
fn check(compiler: &str, app: &Path, source: &str) -> Command {
    let mut c = Command::new(compiler);
    c.current_dir(app).args(["-std=c++23", "-fsyntax-only", "-Wall", "-Wextra", "-Wpedantic", "-Werror"]);
    c.args(["-Wno-tautological-compare", "-Wno-infinite-recursion", "-Iinclude", "-I.", "-Itests"]).arg(source);
    c
}

/// `c++` takes these files of an app of a program in one module.
fn compiles(program: &str, app: &str, sources: &[&str]) {
    let libs = LibPath { dirs: vec![repo().join("libs")], ..LibPath::default() };
    let files = vec![("m".into(), "spec/m.slg".into(), program.into())];
    let (out, _) = written(spec_lang_ir::load_sources_with(files, &libs), app);
    for source in sources {
        let compiled = check("c++", &out, source).output().expect("c++ starts");
        assert!(compiled.status.success(), "{source}: {}", String::from_utf8_lossy(&compiled.stderr));
    }
}

/// An app of the `cli` library: the program, the runtime, the manifest, the library's own files, the checks.
#[test]
fn clang_takes_a_printed_app() {
    if Command::new("clang++").arg("--version").output().is_err() {
        eprintln!("no clang++ on the path: nothing is tested");
        return;
    }
    let (out, sources) = written(spec_lang_ir::load_project(&repo().join("pocs/todo-app/src")), "TodoCpp");
    let refused = std::thread::scope(|scope| {
        let runs: Vec<_> = sources
            .iter()
            .map(|source| {
                let mut clang = check("clang++", &out, source);
                scope.spawn(move || clang.output().expect("clang++ starts"))
            })
            .collect();
        assert!(runs.len() > 10, "an app has more sources than {}", runs.len());
        runs.into_iter()
            .map(|run| run.join().expect("a compiler was run"))
            .filter(|out| !out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stderr).into_owned())
            .collect::<Vec<_>>()
    });
    assert!(refused.is_empty(), "{}", refused.join("\n"));
}

/// `main` gives an app whose program calls itself a deeper stack.
#[test]
fn the_main_of_an_app_that_recurses_compiles() {
    let program = r#"
use cli;

@fails(DivByZero)
pub fn gcd(a: 0..=1000, b: 0..=1000) -> 0..=1000 = if b == 0 then a else gcd(b, a mod b);

@on(cli("gcd"))
@fails(DivByZero)
@uses(out.write)
pub rule show_gcd(a: 0..=1000, b: 0..=1000) = {
  out.line("{gcd(a, b)}");
}

@target(cpp)
@bin("gcd")
app Gcd(rules: [show_gcd]);
"#;
    compiles(program, "Gcd", &["src/main.cpp"]);
}

/// A record that no library meets may hold what `rt::Data` has no shape for, and a program may have no state.
#[test]
fn an_app_without_a_state_whose_records_hold_quantities_compiles() {
    let program = r#"
use cli;

pub type Seen(at: Time, high: Float[m], share: Float);

pub fn seen(n: Int) -> Seen = Seen(n * 1s, high: n.float * 1.5m, share: n.float / 2);

@on(cli("say"))
@uses(out.write)
pub rule say(n: Int) = {
  let s = seen(n);
  out.line("{s.at / 1s} {s.high / 1m} {s.share}");
}

@target(cpp)
@bin("seen")
app Says(rules: [say]);
"#;
    compiles(program, "Says", &["src/program/data.cpp", "src/program/manifest.cpp"]);
}

/// `Row` and `Mark` are met as a state holds them: behind another name with a claim, and inside another record.
#[test]
fn a_record_that_a_library_meets_behind_another_name_crosses() {
    let program = r#"
use cli;

type Mark = Plain | Starred(times: Int);
type Row(from: Int, to: Int, mark: Mark = Plain);
type Ordered = Row where self.from <= self.to;

state rows: List[Ordered];

@on(cli("add"))
@uses(rows.write)
pub rule add(n: 0..=9) = {
  rows.push(Row(n, to: n + 1, mark: Starred(n)));
}

@target(cpp)
@bin("rows")
app Rows(rules: [add]);
"#;
    compiles(program, "Rows", &["src/program/data.cpp", "src/program/manifest.cpp"]);
}
