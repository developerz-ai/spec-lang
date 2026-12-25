//! The programs of the repository.

use spec_lang_ir::{Program, load_project};
use std::path::{Path, PathBuf};

/// Every program of the corpus and of the proofs of concept.
pub fn programs() -> Vec<Program> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let corpus = std::fs::read_dir(repo.join("src/corpus")).unwrap().map(|e| e.unwrap().path());
    let pocs = ["pocs/todo-app/src", "pocs/platformer/src"].map(|d| repo.join(d));
    let dirs: Vec<PathBuf> = corpus.filter(|d| d.is_dir()).chain(pocs).collect();
    assert!(dirs.len() > 200, "found only {} programs", dirs.len());
    dirs.iter().map(|d| load_project(d).unwrap_or_else(|e| panic!("{}", e.render()))).collect()
}
