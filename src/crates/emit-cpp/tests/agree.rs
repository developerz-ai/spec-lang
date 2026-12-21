//! A few programs of the corpus printed as one batch project: every check ends in C++ as it does in the LIR's
//! evaluator, whole and in shards. It needs `cmake` and `c++`, as every printed project does.

#![allow(clippy::panic, clippy::expect_used)]

use spec_lang_emit_cpp::PRINTER;
use spec_lang_lir::eval::{Config, run_all};
use spec_lang_lir::{Lir, Printer};
use std::path::Path;
use std::process::{Command, Output};

/// Of `src/corpus/`: defaults, names, order of ends, undone writes, recursive types, and what nothing reads.
const PROGRAMS: [&str; 7] = [
    "defaults-that-end",
    "evaluation-order",
    "names-of-a-runtime",
    "order-of-ends",
    "state-undeclared-writes",
    "types-in-circles",
    "unused-values",
];

fn programs() -> Vec<(String, Lir)> {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let lowered = |name: &str| {
        let program = spec_lang_ir::load_project(&corpus.join(name)).unwrap_or_else(|f| panic!("{}", f.render()));
        let errors = spec_lang_check::check(&program);
        assert!(errors.is_empty(), "{errors:?}");
        spec_lang_lir::lower(&program).unwrap_or_else(|ds| panic!("{ds:?}"))
    };
    PROGRAMS.iter().map(|name| (name.to_string(), lowered(name))).collect()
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
    let wrong = run(&test, &[PROGRAMS[0], "--shard", "2/2"]);
    assert_eq!((wrong.status.code(), wrong.stdout.is_empty()), (Some(2), true));
}
