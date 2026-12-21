//! A walk meets every expression once, however blocks and lambdas nest.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_ir::visit::{exprs_of, walk_expr, walk_stmts_in_expr};
use spec_lang_ir::*;
use std::collections::BTreeMap;
use std::path::Path;

/// How often a walk of everything `p` declares meets each expression.
fn meetings(p: &Program) -> BTreeMap<*const Expr, u32> {
    let mut met = BTreeMap::new();
    for d in p.modules.iter().flat_map(|m| &m.decls) {
        for e in exprs_of(p, *d) {
            walk_expr(p, e, &mut |x| *met.entry(std::ptr::from_ref(x)).or_insert(0) += 1);
        }
    }
    met
}

/// `n` when it is above 0, through a lambda with a block in a lambda with a block, `depth` times.
fn nested(depth: usize) -> Program {
    let body = (0..depth)
        .fold("n".to_string(), |inner, i| format!("[n].map(x{i} => {{ let a{i} = 1; return {inner}; }}).sum()"));
    load_sources(vec![("m".into(), "m.slg".into(), format!("fn f(n: Int) -> Int = {body};"))])
        .unwrap_or_else(|f| panic!("{}", f.render()))
}

#[test]
fn every_expression_of_the_corpus_is_met_once() {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let mut seen = 0;
    for dir in std::fs::read_dir(corpus).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_dir()) {
        let p = load_project(&dir).unwrap_or_else(|f| panic!("{}", f.render()));
        let met = meetings(&p);
        let twice = met.values().filter(|n| **n > 1).count();
        assert_eq!(twice, 0, "{}: {twice} of {} expressions are met more than once", dir.display(), met.len());
        seen += met.len();
    }
    assert!(seen > 5000, "only {seen} expressions: is src/corpus there?");
}

#[test]
fn a_walk_grows_with_the_program_and_not_with_its_nesting() {
    let sizes: Vec<u32> = [20, 40].map(|depth| meetings(&nested(depth)).values().sum()).to_vec();
    // Each level adds the same few expressions; one more visit per level would double at each of them.
    assert!(sizes[1] < sizes[0] * 3, "{sizes:?}");
    let p = nested(40);
    let mut stmts = 0;
    let d = p.find_decl("f").unwrap();
    exprs_of(&p, d).into_iter().for_each(|e| walk_stmts_in_expr(&p, e, &mut |_| stmts += 1));
    assert_eq!(stmts, 80);
}
