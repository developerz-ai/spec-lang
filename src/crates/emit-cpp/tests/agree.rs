//! Small programs, one for each thing the corpus does not show, printed as one batch project: every check ends in C++
//! as it does in the LIR's evaluator. It needs `cmake` and `c++`, as every printed project does.

#![allow(clippy::panic, clippy::expect_used)]

use spec_lang_emit_cpp::PRINTER;
use spec_lang_lir::eval::{Config, run_all};
use spec_lang_lir::{Lir, Printer};
use std::path::Path;
use std::process::{Command, Output};

fn programs() -> Vec<(String, Lir)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/programs");
    let entries = std::fs::read_dir(&dir).expect("tests/programs");
    let mut all: Vec<(String, Lir)> = entries
        .map(|e| {
            let path = e.expect("a directory entry").path();
            let program = spec_lang_ir::load_project(&path).unwrap_or_else(|f| panic!("{}", f.render()));
            let errors = spec_lang_check::check(&program);
            assert!(errors.is_empty(), "{errors:?}");
            let lir = spec_lang_lir::lower(&program).unwrap_or_else(|ds| panic!("{ds:?}"));
            (path.file_name().expect("a name").to_string_lossy().into_owned(), lir)
        })
        .collect();
    all.sort_by(|a, b| a.0.cmp(&b.0));
    all
}

fn run(script: &Path, args: &[&str]) -> Output {
    Command::new(script).args(args).output().unwrap_or_else(|e| panic!("{}: {e}", script.display()))
}

/// The text of a field of a check's line.
fn field<'a>(line: &'a str, name: &str) -> &'a str {
    let rest = line.split_once(&format!("\"{name}\": \"")).unwrap_or_else(|| panic!("no {name} in {line}")).1;
    rest.split_once('"').map_or(rest, |(text, _)| text)
}

#[test]
fn every_check_ends_as_the_evaluator_says() {
    let programs = programs();
    let project = Path::new(env!("CARGO_TARGET_TMPDIR")).join("agree");
    // What an earlier run built is kept: only a file that changed is compiled again.
    let batch: Vec<(&str, &Lir)> = programs.iter().map(|(name, lir)| (name.as_str(), lir)).collect();
    for f in PRINTER.batch(&batch).unwrap_or_else(|ds| panic!("{ds:?}")) {
        let path = project.join(&f.path);
        if std::fs::read(&path).is_ok_and(|old| old == f.bytes) {
            continue;
        }
        std::fs::create_dir_all(path.parent().expect("a file has a folder")).expect("mkdir");
        std::fs::write(&path, &f.bytes).expect("write");
        #[cfg(unix)]
        if f.executable {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        }
    }
    let names: Vec<&str> = batch.iter().map(|(name, _)| *name).collect();
    let built = run(&project.join("bin/build"), &names);
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));

    let test = project.join("bin/test");
    for (name, lir) in &programs {
        let expected: Vec<(String, &str)> =
            run_all(lir, Config::default()).into_iter().map(|c| (c.name, c.status.as_str())).collect();
        let out = run(&test, &[name.as_str()]);
        let said = String::from_utf8_lossy(&out.stdout);
        let got: Vec<(String, &str)> =
            said.lines().map(|l| (field(l, "check").to_string(), field(l, "status"))).collect();
        assert_eq!(got, expected, "{name}: {said}{}", String::from_utf8_lossy(&out.stderr));
        assert!(out.status.success(), "{name}: a failing check is a line, not an exit code");

        let shard = |i: &str| String::from_utf8_lossy(&run(&test, &[name, "--shard", i]).stdout).into_owned();
        let (even, odd) = (shard("0/2"), shard("1/2"));
        let mut halves = [even.lines(), odd.lines()];
        for (k, line) in said.lines().enumerate() {
            assert_eq!(halves[k % 2].next(), Some(line), "{name}");
        }
    }
    let wrong = run(&test, &["order", "--shard", "2/2"]);
    assert_eq!((wrong.status.code(), wrong.stdout.is_empty()), (Some(2), true));
}
