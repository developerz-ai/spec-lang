//! The order of declarations carries no meaning: every corpus program says the same with those of each file in another
//! order. What has an order is inside a declaration: variants, fields, guards, rows, statements.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "support/refused.rs"]
mod refused;

use spec_lang_ir::{LibPath, Texts, load_texts, read_project};
use spec_lang_lir::{eval, lower};
use spec_lang_syntax::{FileId, parse_all};
use spec_lang_testing::{Config, run_all};
use spec_lang_types::Checked;
use spec_lang_world::Rng;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Each check, and how it ended: `pass`, `fail` or `blocked`.
type Said = BTreeMap<String, String>;

fn programs() -> Vec<PathBuf> {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let entries = std::fs::read_dir(corpus).unwrap().map(|e| e.unwrap().path());
    let mut out: Vec<PathBuf> = entries.filter(|e| e.is_dir()).collect();
    out.sort();
    assert!(out.len() > 200, "found only {} programs", out.len());
    out
}

/// The files with their declarations put in another order by `order`, which gets their number.
fn reordered(texts: &Texts, mut order: impl FnMut(usize) -> Vec<usize>) -> Texts {
    let one = |(path, text): (&PathBuf, &String)| {
        let (file, errors) = parse_all(FileId(0), text);
        assert!(errors.is_empty(), "{}: {errors:?}", path.display());
        let slice = |s: spec_lang_syntax::Span| &text[s.lo as usize..s.hi as usize];
        let uses = file.uses.iter().map(|u| slice(u.span));
        let decls = order(file.decls.len()).into_iter().map(|i| slice(file.decls[i].span));
        (path.clone(), uses.chain(decls).collect::<Vec<_>>().join("\n") + "\n")
    };
    texts.iter().map(one).collect()
}

fn checked(dir: &Path, texts: &Texts) -> Checked {
    let program = load_texts(dir, texts, &LibPath::for_project(dir)).unwrap_or_else(|f| panic!("{}", f.render()));
    spec_lang_check::check(program).unwrap_or_else(|f| panic!("{}: {:?}", dir.display(), f.errors))
}

/// Few samples, for each program runs six times. Another order draws others, so where a law is false they have to be
/// enough to show it in each: of two traces that a law compares one pair in nine does, in `laws-over-two-traces-in-a-world`.
fn config(program: &Checked) -> Config {
    let compares = program.prog.laws.iter().any(|l| l.traces().count() > 1);
    Config { runs: 20, traces: if compares { 100 } else { 20 }, jobs: 1, ..Config::default() }
}

fn engine(program: &Checked) -> Said {
    let checks = run_all(program, config(program)).checks;
    checks.into_iter().map(|c| (c.name, c.status.as_str().to_lowercase())).collect()
}

fn lir(dir: &Path, program: &Checked) -> Said {
    let lir = lower(program).unwrap_or_else(|ds| panic!("{}: {ds:?}", dir.display()));
    eval::run_all(&lir, config(program)).into_iter().map(|c| (c.name, c.status.as_str().to_string())).collect()
}

fn shuffled(n: usize, rng: &mut Rng) -> Vec<usize> {
    let mut left: Vec<usize> = (0..n).collect();
    let mut out = Vec::with_capacity(n);
    while !left.is_empty() {
        let i = usize::try_from(rng.below(u64::try_from(left.len()).unwrap())).unwrap();
        out.push(left.remove(i));
    }
    out
}

/// The program at `dir` says the same in reverse and in three random orders. Whether it has an order to change.
fn says_the_same(dir: &Path) -> bool {
    let texts = read_project(dir).unwrap_or_else(|f| panic!("{}", f.render()));
    let as_written = engine(&checked(dir, &texts));
    let reversed = reordered(&texts, |n| (0..n).rev().collect());
    let program = checked(dir, &reversed);
    assert_eq!(engine(&program), as_written, "{} in reverse", dir.display());
    // What it refuses it says nothing of; `agree.rs` holds it to that.
    if refused::by_the_lir(dir).is_none() {
        assert_eq!(lir(dir, &program), as_written, "the LIR of {} in reverse", dir.display());
    }
    for seed in 0..3 {
        let mut rng = Rng::new(seed);
        let shuffled = reordered(&texts, |n| shuffled(n, &mut rng));
        assert_eq!(engine(&checked(dir, &shuffled)), as_written, "{} shuffled with seed {seed}", dir.display());
    }
    reversed != texts
}

#[test]
fn every_program_says_the_same_in_every_order() {
    let programs = programs();
    let next = AtomicUsize::new(0);
    let one_after_another = || {
        let mine = std::iter::from_fn(|| programs.get(next.fetch_add(1, Ordering::Relaxed)));
        mine.filter(|dir| says_the_same(dir)).count()
    };
    let moved: usize = std::thread::scope(|s| {
        let threads: Vec<_> = (0..8).map(|_| s.spawn(one_after_another)).collect();
        threads.into_iter().map(|t| t.join().unwrap()).sum()
    });
    assert!(moved >= 39, "only {moved} programs have an order to change");
}
