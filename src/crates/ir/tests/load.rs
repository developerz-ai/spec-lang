//! Which files are a program, and what a text that is none says.

#![allow(clippy::unwrap_used, clippy::panic)]

use spec_lang_ir::*;
use std::path::{Path, PathBuf};

/// `m` over the library `box`, whose files are held in memory.
fn load(module: &str, library: &[(&str, &str)]) -> Result<Program, LoadFailure> {
    let file = |(name, text): &(&str, &str)| (PathBuf::from(format!("libs/box/{name}.slg")), text.to_string());
    let libs = LibPath { dirs: vec!["libs".into()], files: library.iter().map(file).collect() };
    load_sources_with(vec![("m".into(), "m.slg".into(), module.into())], &libs)
}

fn errors(r: Result<Program, LoadFailure>) -> Vec<String> {
    let e = r.err().unwrap();
    e.errors.iter().map(|d| format!("{} {}", d.code, e.sources.location(d.span.unwrap()))).collect()
}

#[test]
fn every_syntax_error_is_reported() {
    let found = errors(load("fn a(x: Int) -> Int = x +;\nfn b(x: Int) -> Int = x;\nfn c(x: Int) -> Int = );\n", &[]));
    assert_eq!(found, ["E-PARSE m.slg:1:26", "E-PARSE m.slg:3:23"]);
}

#[test]
fn every_syntax_error_of_a_library_is_reported() {
    let vocab = "@allows(app) note box(;\n@allows(app) note lid(size: 1..=9);\n@allows(app) note rim(;\n";
    let found = errors(load("use box;\n", &[("vocab", vocab), ("contract", "fn f( = 1;\n")]));
    let at = ["vocab.slg:1:23", "vocab.slg:3:23", "contract.slg:1:7"].map(|at| format!("E-PARSE libs/box/{at}"));
    assert_eq!(found, at);
}

#[test]
fn the_hash_of_a_library_is_over_each_of_its_files() {
    let hash = |library: &[(&str, &str)]| load("use box;\n", library).unwrap().library("box").unwrap().hash;
    let note = ("vocab", "@allows(app) note box(size: 1..=9);\n");
    let base = hash(&[note]);
    assert_eq!(base, hash(&[note]));
    let others = [
        hash(&[("vocab", "@allows(app) note box(size: 1..=8);\n")]),
        hash(&[note, ("contract", "")]),
        hash(&[note, ("pretend", "")]),
        hash(&[note, ("contract", "pub const n: Int = 1;\n")]),
    ];
    for (i, h) in others.iter().enumerate() {
        assert_ne!(*h, base, "{i}");
        assert!(!others[..i].contains(h), "{i}");
    }
}

#[test]
fn what_tools_write_and_what_is_hidden_is_no_module() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("load-skips");
    let _ = std::fs::remove_dir_all(&dir);
    for file in [
        "a.slg",
        "sub/b.slg",
        "sub/out.slg",
        "out/c.slg",
        "sub/target/d.slg",
        "node_modules/e.slg",
        ".f/g.slg",
        ".h.slg",
    ] {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "const n: Int = 1;\n").unwrap();
    }
    let p = load_project(&dir).unwrap_or_else(|e| panic!("{}", e.render()));
    let names: Vec<&str> = p.modules.iter().skip(1).map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["a", "sub.b", "sub.out"]);
}
