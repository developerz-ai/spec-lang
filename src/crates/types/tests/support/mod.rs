//! The programs of the repository, and what stands in one.

#![allow(dead_code)]

use spec_lang_ir::visit::{exprs_of, walk_block, walk_expr};
use spec_lang_ir::{DeclRef, Expr, Program, load_sources};
use std::path::{Path, PathBuf};

/// Every program of the corpus and of the proofs of concept.
pub fn projects() -> Vec<PathBuf> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let corpus = std::fs::read_dir(repo.join("src/corpus")).unwrap().map(|e| e.unwrap().path());
    let mut dirs: Vec<PathBuf> = corpus.filter(|d| d.is_dir()).collect();
    dirs.sort();
    assert!(dirs.len() > 200, "found only {} programs", dirs.len());
    dirs.extend(["pocs/todo-app/src", "pocs/platformer/src"].map(|d| repo.join(d)));
    dirs
}

/// A program of one module, `m`.
pub fn program(src: &str) -> Program {
    load_sources(vec![("m".into(), "m.slg".into(), src.into())]).unwrap_or_else(|e| panic!("{}", e.render()))
}

/// Every expression of what the program itself declares.
pub fn expressions(p: &Program) -> Vec<&Expr> {
    let mut out = Vec::new();
    for d in p.own() {
        exprs_of(p, d).into_iter().for_each(|e| walk_expr(p, e, &mut |x| out.push(x)));
        if let DeclRef::Test(t) = d {
            walk_block(p, &p.test(t).body, &mut |x| out.push(x));
        }
    }
    out
}
