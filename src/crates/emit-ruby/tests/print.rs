//! The printer on real programs: what it writes is stable, parses as Ruby without a warning, and an app gets
//! its libraries' runtimes. The corpus judge (`src/bin/corpus`) says the printed checks agree with the engine.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_emit_ruby::PRINTER;
use spec_lang_lir::eval::Config;
use spec_lang_lir::{Lir, OutFile, Printer};
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// Small programs, one for each thing the corpus does not show.
fn programs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/programs")
}

fn lower(project: &Path) -> Lir {
    let prog = spec_lang_ir::load_project(project).unwrap_or_else(|f| panic!("{}", f.render()));
    let errors = spec_lang_check::check(&prog);
    assert!(errors.is_empty(), "{project:?} does not check");
    spec_lang_lir::lower(&prog).unwrap_or_else(|ds| panic!("{project:?} does not lower: {ds:?}"))
}

fn write(dir: &Path, files: &[OutFile]) {
    for f in files {
        let path = dir.join(&f.path);
        std::fs::create_dir_all(path.parent().expect("a file has a folder")).expect("mkdir");
        std::fs::write(&path, &f.bytes).expect("write");
        #[cfg(unix)]
        if f.executable {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        }
    }
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("emit-ruby-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// Whether `ruby` runs here; without it the tests that run Ruby say so and stop.
fn ruby() -> bool {
    let found = Command::new("ruby").arg("--version").output().is_ok_and(|o| o.status.success());
    if !found {
        eprintln!("ruby is not installed: the printed files were not run");
    }
    found
}

fn path<'a>(files: &'a [OutFile], path: &str) -> &'a OutFile {
    files.iter().find(|f| f.path == path).unwrap_or_else(|| panic!("no file {path}"))
}

#[test]
fn the_same_program_prints_the_same_bytes() {
    let project = repo().join("pocs/todo-app/src");
    let (one, two) =
        (PRINTER.tests(&lower(&project)).expect("prints"), PRINTER.tests(&lower(&project)).expect("prints"));
    assert_eq!(one, two);
    let mut paths: Vec<&str> = one.iter().map(|f| f.path.as_str()).collect();
    let all = paths.len();
    paths.sort_unstable();
    paths.dedup();
    assert_eq!(paths.len(), all, "a path is written twice");
}

#[test]
fn every_file_names_its_source_and_no_path_of_this_machine() {
    let files = PRINTER.app(&lower(&repo().join("pocs/todo-app/src")), "TodoRuby").expect("prints");
    let board = String::from_utf8(path(&files, "lib/todo/board.rb").bytes.clone()).expect("utf-8");
    assert!(board.contains("from module todo.board (todo/board.slg)"), "{board}");
    assert!(board.contains("# rule add (todo/board.slg:21)"), "{board}");
    let here = repo().canonicalize().expect("the checkout").to_string_lossy().into_owned();
    for f in &files {
        let text = String::from_utf8_lossy(&f.bytes);
        assert!(!text.contains(&here), "{} holds a path of this machine", f.path);
    }
}

#[test]
fn an_app_gets_its_libraries_runtimes_and_an_executable() {
    let files = PRINTER.app(&lower(&repo().join("pocs/todo-app/src")), "TodoRuby").expect("prints");
    assert!(path(&files, "exe/todo").executable);
    assert!(path(&files, "bin/test").executable);
    path(&files, "lib/libs/cli.rb");
    path(&files, "lib/libs/cli/store/codec.rb");
    path(&files, "test/libs/cli/store_test.rb");
    let glue = String::from_utf8(path(&files, "lib/app.rb").bytes.clone()).expect("utf-8");
    assert!(glue.contains("PROGRAM.apps.fetch(\"TodoRuby\")") && glue.contains("LIBRARIES = [Libs::Cli]"), "{glue}");
    assert!(files.iter().all(|f| !f.path.ends_with("runtime.conf") && !f.path.ends_with("README.md")));

    let game = PRINTER.app(&lower(&repo().join("pocs/platformer/src")), "SkyhopRuby").expect("prints");
    assert!(path(&game, "exe/skyhop").executable);
    let glue = String::from_utf8(path(&game, "lib/app.rb").bytes.clone()).expect("utf-8");
    assert!(glue.contains("LIBRARIES = [Libs::Game, Libs::Cli, Libs::Raylib]"), "{glue}");
    let gemfile = String::from_utf8(path(&game, "Gemfile").bytes.clone()).expect("utf-8");
    assert!(gemfile.contains("gem \"ffi\", \"1.17.4\""), "{gemfile}");
}

#[test]
fn an_app_that_is_not_there_is_refused() {
    let lir = lower(&repo().join("pocs/todo-app/src"));
    let errors = PRINTER.app(&lir, "NoSuchApp").expect_err("no such app");
    assert_eq!(errors[0].code, "E-UNSUPPORTED");
}

#[test]
fn every_printed_file_parses_without_a_warning() {
    if !ruby() {
        return;
    }
    for (name, files) in [
        ("todo", PRINTER.app(&lower(&repo().join("pocs/todo-app/src")), "TodoRuby").expect("prints")),
        ("skyhop", PRINTER.app(&lower(&repo().join("pocs/platformer/src")), "SkyhopRuby").expect("prints")),
        ("loops", PRINTER.tests(&lower(&repo().join("src/corpus/f19-loops-var-return"))).expect("prints")),
    ] {
        let dir = scratch(name);
        write(&dir, &files);
        let ruby_files: Vec<PathBuf> = files
            .iter()
            .filter(|f| f.path.ends_with(".rb") || f.path.starts_with("exe/") || f.path == "bin/test")
            .map(|f| dir.join(&f.path))
            .collect();
        let out = Command::new("ruby").arg("-wc").args(&ruby_files).output().expect("ruby runs");
        let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert!(out.status.success() && !said.contains("warning"), "{name}: {said}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// The project printed for `project`, in a scratch directory.
fn printed(name: &str, project: &Path) -> PathBuf {
    let dir = scratch(name);
    write(&dir, &PRINTER.tests(&lower(project)).expect("prints"));
    dir
}

/// What `bin/test` prints, a line per check, and its exit code.
fn run(dir: &Path, options: &[&str]) -> (Vec<String>, Option<i32>) {
    let out = Command::new("ruby").arg("-w").arg(dir.join("bin/test")).args(options).output().expect("bin/test runs");
    let warnings = String::from_utf8_lossy(&out.stderr);
    assert!(!warnings.contains("warning"), "{warnings}");
    (String::from_utf8_lossy(&out.stdout).lines().map(String::from).collect(), out.status.code())
}

/// The text of a field of a check's line.
fn field<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let (_, rest) = line.split_once(&format!("\"{name}\": \""))?;
    rest.split_once('"').map(|(text, _)| text)
}

/// Every check of `tests/programs/<name>` ends in Ruby as it does in the LIR's evaluator.
fn agrees(name: &str) {
    if !ruby() {
        return;
    }
    let project = programs().join(name);
    let expected: Vec<(String, &str)> = spec_lang_lir::eval::run_all(&lower(&project), Config::default())
        .into_iter()
        .map(|c| (c.name, c.status.as_str()))
        .collect();
    let dir = printed(name, &project);
    let (lines, _) = run(&dir, &["--jobs", "2"]);
    let got: Vec<(String, &str)> = lines
        .iter()
        .map(|l| (field(l, "check").expect("a name").to_string(), field(l, "status").expect("a status")))
        .collect();
    assert_eq!(got, expected, "{lines:#?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_value_outside_its_type_stops_wherever_it_is_made_or_written() {
    agrees("claims");
}

#[test]
fn a_write_takes_its_value_then_its_keys() {
    agrees("keys");
}

#[test]
fn a_name_ruby_needs_does_not_meet_a_declared_one() {
    agrees("names");
}

#[test]
fn a_row_on_a_test_is_a_run_of_it() {
    agrees("rows");
}

#[test]
fn what_has_no_end_stops() {
    agrees("ends");
}

#[test]
fn a_check_line_has_a_status_and_when_it_passes_a_digest() {
    if !ruby() {
        return;
    }
    let project = repo().join("src/corpus/f24-rule-atomic");
    let dir = printed("atomic", &project);
    let few = ["--runs", "10", "--traces", "10"];
    let (lines, code) = run(&dir, &[&["--jobs", "1"], &few[..]].concat());
    assert_eq!((lines.len(), code), (lower(&project).checks.len(), Some(0)));
    for line in &lines {
        assert_eq!((field(line, "status"), field(line, "digest").map(str::len)), (Some("pass"), Some(16)), "{line}");
    }

    let shard = |i: &str| run(&dir, &[&["--shard", i], &few[..]].concat()).0;
    let (even, odd) = (shard("0/2"), shard("1/2"));
    for (k, line) in lines.iter().enumerate() {
        assert_eq!((if k % 2 == 0 { &even } else { &odd }).get(k / 2), Some(line));
    }
    for wrong in ["2/2", "0/0", "1", "-1/2"] {
        assert_eq!(run(&dir, &["--shard", wrong]), (Vec::new(), Some(2)), "{wrong}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The vectors of `scripts/corpus/README.md`.
#[test]
fn a_digest_is_fnv_1a_over_lines() {
    if !ruby() {
        return;
    }
    let dir = printed("digest", &repo().join("src/corpus/f24-rule-atomic"));
    let script = "require 'spec/testing'
        [[], ['true'], ['n = 2', 'fail Missing', 'board.next_no = 3'], ['t = \"é😀\"']].each do |lines|
          puts lines.each_with_object(Spec::Testing::Digest.new) { |line, digest| digest.line(line) }
        end";
    let out = Command::new("ruby").arg("-I").arg(dir.join("lib")).args(["-e", script]).output().expect("ruby runs");
    let said = String::from_utf8_lossy(&out.stdout);
    let expected = ["cbf29ce484222325", "8c178da7271cb65d", "ac781f2d3272f319", "c3246ce1a0f63f07"];
    assert_eq!(said.lines().collect::<Vec<_>>(), expected, "{}", String::from_utf8_lossy(&out.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_rule_names_every_state_a_call_of_it_writes() {
    let files = PRINTER.tests(&lower(&programs().join("writes"))).expect("prints");
    let program = String::from_utf8(path(&files, "lib/program.rb").bytes.clone()).expect("utf-8");
    for (rule, writes) in [
        ("quiet", Some("writes: %w[writes.n]")),
        ("through", Some("writes: %w[writes.n]")),
        ("both", Some("writes: %w[writes.n writes.seen]")),
        ("look", None),
    ] {
        let name = format!("\"writes.{rule}\"");
        let mut entries = program.split("\n  p.").filter(|e| e.starts_with("rule(") && e.contains(&name));
        let entry = entries.next().unwrap_or_else(|| panic!("no {rule}: {program}"));
        assert_eq!(entry.contains("writes:"), writes.is_some(), "{entry}");
        assert!(writes.is_none_or(|w| entry.contains(w)), "{entry}");
    }
}

#[test]
fn a_projects_provenance_points_at_the_declarations() {
    let files = PRINTER.tests(&lower(&repo().join("pocs/todo-app/src"))).expect("prints");
    let text = |p: &str| String::from_utf8(path(&files, p).bytes.clone()).expect("utf-8");
    let spans = text("provenance.json");
    let add = spans.lines().find(|l| l.contains("\"decl\":\"todo.board.add\"")).expect("a span of the rule");
    let number = |name: &str| -> usize {
        let (_, rest) = add.split_once(&format!("\"{name}\":")).expect("a line number");
        rest.split_once(',').expect("a comma").0.parse().expect("a number")
    };
    let board = text("lib/todo/board.rb");
    let lines: Vec<&str> = board.lines().collect();
    assert_eq!(lines[number("start") - 1].trim(), "# rule add (todo/board.slg:21)");
    assert_eq!(lines[number("end") - 1], "    end");
}
