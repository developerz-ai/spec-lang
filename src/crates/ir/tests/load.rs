//! Which files are a program, and what a text that is none says.

#![allow(clippy::unwrap_used, clippy::panic)]

use spec_lang_ir::*;
use spec_lang_wire::shown;
use std::path::{Path, PathBuf};

/// `m` over the library `box`, whose files are held in memory.
fn load(module: &str, library: &[(&str, &str)]) -> Result<Program, LoadFailure> {
    let file = |(name, text): &(&str, &str)| (PathBuf::from(format!("libs/box/{name}.slg")), text.to_string());
    let libs = LibPath { dirs: vec!["libs".into()], files: library.iter().map(file).collect(), ..LibPath::default() };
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
    // The same of a path alone, and what is left out is said.
    assert!(["a.slg", "sub/b.slg", "sub/out.slg"].iter().all(|f| is_source(Path::new(f))));
    let left_out = ["out/c.slg", "sub/target/d.slg", "node_modules/e.slg", ".f/g.slg", ".h.slg", "a.md"];
    assert!(!left_out.iter().any(|f| is_source(Path::new(f))));
    assert_eq!(not_read(&dir).unwrap(), ["node_modules", "out", "sub/target"].map(PathBuf::from));
    assert_eq!(not_read(&dir.join("a.slg")).unwrap(), Vec::<PathBuf>::new());
}

/// Module order is that of the files, whatever their names sort like as text: `a/b.slg` before `a-b.slg`.
#[test]
fn texts_load_as_the_files_they_are() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("load-texts");
    let _ = std::fs::remove_dir_all(&dir);
    for file in ["a_b.slg", "a.slg", "a/b.slg"] {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "const n: Int = 1;\r\n").unwrap();
    }
    let modules = |p: &Program| p.modules.iter().skip(1).map(|m| (m.name.clone(), m.path.clone())).collect::<Vec<_>>();
    let mut texts = read_project(&dir).unwrap();
    assert_eq!(texts.values().collect::<Vec<_>>(), ["const n: Int = 1;\n"; 3]);
    let libs = LibPath::default();
    let from_disk = modules(&load_project_with(&dir, &libs).unwrap());
    let name = |m: &(String, String)| m.0.clone();
    assert_eq!(from_disk.iter().map(name).collect::<Vec<_>>(), ["a.b", "a", "a_b"]);
    assert!(from_disk[0].1.ends_with("load-texts/a/b.slg"));
    texts.insert("c.slg".into(), "const m: Int = 2;\n".into());
    texts.remove(Path::new("a.slg"));
    let edited = load_texts(&dir, &texts, &libs).unwrap();
    assert_eq!(modules(&edited).iter().map(name).collect::<Vec<_>>(), ["a.b", "a_b", "c"]);
    // One file is a project of one text.
    let file = dir.join("a.slg");
    assert_eq!(read_project(&file).unwrap().keys().collect::<Vec<_>>(), [Path::new("a.slg")]);
    assert_eq!(modules(&load_project(&file).unwrap()), [("a".to_string(), shown(&file))]);
}
