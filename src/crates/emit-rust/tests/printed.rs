//! What is printed for the programs of `lir/src/values.rs`, built and run: every line of `lir/vectors/values.tsv`,
//! on parameters and on literals, and the cases worked out by hand.

#![allow(clippy::panic, clippy::expect_used)]

use spec_lang_emit_rust::PRINTER;
use spec_lang_lir::values::{self, End};
use spec_lang_lir::{Lir, Printer, TestsMode};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

const VECTORS: &str = include_str!("../../lir/vectors/values.tsv");

/// How each check of the program ends, by its name: the code it stops with, nothing when it passes.
fn ends(name: &str, lir: &Lir) -> BTreeMap<String, String> {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("emit-rust-{name}"));
    let files = PRINTER.tests(lir, &TestsMode::default()).unwrap_or_else(|ds| panic!("{ds:?}"));
    for f in files {
        let path = dir.join(&f.path);
        std::fs::create_dir_all(path.parent().unwrap_or(&dir)).expect("a folder");
        // A file that is as it was is not compiled again.
        if std::fs::read(&path).ok().as_ref() != Some(&f.bytes) {
            std::fs::write(&path, &f.bytes).expect("a file");
        }
    }
    let mut run = Command::new(env!("CARGO"));
    let run = run.args(["run", "--quiet", "--offline"]).current_dir(&dir).env("CARGO_TARGET_DIR", dir.join("target"));
    let out = run.output().expect("cargo");
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.is_empty(), "{said}");
    let field = |line: &str, key: &str| {
        let from = line.split_once(&format!("\"{key}\": \""))?.1;
        Some(from[..from.find('"')?].to_string())
    };
    let end = |line: &str| Some((field(line, "check")?, field(line, "code").unwrap_or_default()));
    String::from_utf8_lossy(&out.stdout).lines().filter_map(end).collect()
}

/// Builds and runs the program: every check ends as `expected` says.
fn hold(name: &str, (lir, expected): (Lir, Vec<End>)) {
    let ends = ends(name, &lir);
    assert_eq!(ends.len(), expected.len());
    let ended = |check: &str| ends.get(check).map_or("nothing", String::as_str);
    let wrong: Vec<String> = expected
        .iter()
        .filter(|e| ended(&e.check) != e.stops.unwrap_or_default())
        .map(|e| format!("{}: {}\n    ended with `{}`", e.check, e.line, ended(&e.check)))
        .collect();
    assert!(wrong.is_empty(), "{} of {}:\n{}", wrong.len(), expected.len(), wrong.join("\n"));
}

#[test]
fn every_line_of_the_vectors_holds_of_what_is_printed() {
    hold("values", values::program(VECTORS).unwrap_or_else(|why| panic!("{why}")));
}

#[test]
fn arithmetic_on_named_numbers_gives_named_numbers() {
    hold("named", values::named());
}

#[test]
fn a_declared_type_lets_its_own_values_through() {
    hold("declared", values::declared().unwrap_or_else(|why| panic!("{why}")));
}

#[test]
fn an_index_outside_an_array_is_a_broken_claim() {
    hold("arrays", values::arrays());
}

#[test]
fn every_kind_of_body_does_what_it_says() {
    hold("bodies", values::bodies());
}
