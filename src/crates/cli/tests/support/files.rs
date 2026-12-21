//! Finding what a test reads.

use std::path::{Path, PathBuf};

/// `path` from the repository root.
pub fn repo(path: &str) -> PathBuf {
    std::fs::canonicalize(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..").join(path)).unwrap()
}

/// The entries of `dir`, sorted.
pub fn entries(dir: &Path) -> Vec<PathBuf> {
    let read = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    let mut out: Vec<PathBuf> = read.map(|e| e.unwrap().path()).collect();
    out.sort();
    out
}

/// Every file with the extension `ext` under `dir`, in path order.
pub fn walk(dir: &Path, ext: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for e in entries(dir) {
        if e.is_dir() {
            out.extend(walk(&e, ext));
        } else if e.extension().is_some_and(|x| x == ext) {
            out.push(e);
        }
    }
    out
}
