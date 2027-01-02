//! Small programs, and every program of the repository.

#![allow(dead_code)]

use spec_lang_ident::{DeclEntry, Index, Moves};
use spec_lang_ir::{DeclRef, LibPath, Program, load_project, load_sources_with};
use std::path::{Path, PathBuf};

/// A program of modules, each a name and its text, over a library `box` kept in memory.
pub fn program(modules: &[(&str, &str)]) -> Program {
    with_library(modules, "@allows(app) note box(size: 1..=9);\n@uses(ink.write) handler pen { rule dot(); }\n")
}

pub fn with_library(modules: &[(&str, &str)], vocab: &str) -> Program {
    let sources = modules.iter().map(|(name, text)| (name.to_string(), format!("{name}.slg"), text.to_string()));
    let files = [(PathBuf::from("libs/box/vocab.slg"), vocab.to_string())].into();
    let libs = LibPath { dirs: vec!["libs".into()], files, ..LibPath::default() };
    match load_sources_with(sources.collect(), &libs) {
        Ok(p) => p,
        Err(e) => panic!("{}", e.render()),
    }
}

/// A program of one module, `m`.
pub fn module(text: &str) -> Program {
    program(&[("m", text)])
}

pub fn index(p: &Program) -> Index {
    Index::of(p, &Moves::default())
}

/// The entry of `name` in a program of one module, `m`.
pub fn entry(text: &str, name: &str) -> DeclEntry {
    index(&module(text)).by_name(&format!("m.{name}")).unwrap().clone()
}

pub fn decl(p: &Program, name: &str) -> DeclRef {
    p.find_decl(name).unwrap()
}

/// Every program of the corpus and of the proofs of concept, by its directory.
pub fn corpus() -> Vec<(String, PathBuf)> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(repo.join("src/corpus"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|d| d.is_dir())
        .chain(["pocs/todo-app/src", "pocs/platformer/src"].map(|d| repo.join(d)))
        .collect();
    dirs.sort();
    assert!(dirs.len() > 200, "found only {} programs", dirs.len());
    dirs.into_iter().map(|d| (d.strip_prefix(&repo).unwrap().display().to_string(), d)).collect()
}

pub fn load(dir: &Path) -> Program {
    match load_project(dir) {
        Ok(p) => p,
        Err(e) => panic!("{}", e.render()),
    }
}
