//! An answer never hangs on how it was worked out: by closures, from a call that was made before, or by going through the
//! tree. Every program of the corpus, of golden/ and every proof of concept is asked twice, once with closures and memory
//! from the first call and once by the tree alone, which runs everything each time, a timer that finds nothing to do too.
//! The whole reports have to be equal: how each check ended and why, the digest of what it saw, the evaluation steps it
//! took. A closure that says something else than the tree is a wrong
//! answer, green for red as easily as red for green.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_testing::{CheckResult, Config, run_all};
use std::path::{Path, PathBuf};

/// The programs are cut in so many tests, which run beside each other.
const PARTS: usize = 16;

fn source(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..").join(path)
}

fn directories(dir: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path());
    let mut out: Vec<PathBuf> = entries.filter(|e| e.is_dir()).collect();
    out.sort();
    out
}

fn programs() -> Vec<PathBuf> {
    let corpus = directories(&source("src/corpus"));
    let golden = directories(&source("src/golden")).iter().flat_map(|code| directories(code)).collect::<Vec<_>>();
    let pocs = directories(&source("pocs")).into_iter().map(|poc| poc.join("src")).filter(|src| src.is_dir());
    let all: Vec<PathBuf> = pocs.chain(corpus).chain(golden).collect();
    assert!(all.len() > 500, "found only {} programs", all.len());
    all
}

/// What is said of each check, but for the time that it took.
fn said(program: &spec_lang_types::Checked, closures_after: Option<u32>) -> Vec<CheckResult> {
    let cfg = Config { runs: 20, traces: 40, jobs: 1, digests: true, closures_after, ..Config::default() };
    let checks = run_all(program, cfg).checks.into_iter();
    checks.map(|check| CheckResult { micros: 0, ..check }).collect()
}

fn answers_are_equal(part: usize) {
    let mut asked = 0;
    for dir in programs().iter().skip(part).step_by(PARTS) {
        // One that is refused has no checks, which `cli/tests/golden.rs` pins.
        let Ok(program) = spec_lang_ir::load_project(dir) else { continue };
        let Ok(program) = spec_lang_check::check(program) else { continue };
        let (by_tree, by_closures) = (said(&program, None), said(&program, Some(1)));
        asked += by_tree.len();
        assert_eq!(by_tree.len(), by_closures.len(), "{}", dir.display());
        for (tree, closures) in by_tree.iter().zip(&by_closures) {
            let is_equal = format!("{tree:?}") == format!("{closures:?}");
            assert!(is_equal, "{}: {}\nby the tree: {tree:#?}\nby closures: {closures:#?}", dir.display(), tree.decl);
        }
    }
    assert!(asked > 50, "only {asked} checks were asked");
}

macro_rules! parts {
    ($($name:ident $part:literal),*) => {
        $(#[test]
        fn $name() {
            answers_are_equal($part);
        })*

        #[test]
        fn no_program_is_left_out() {
            assert_eq!([$($part),*], std::array::from_fn::<usize, PARTS, _>(|part| part));
        }
    };
}

parts!(
    programs_0 0, programs_1 1, programs_2 2, programs_3 3, programs_4 4, programs_5 5, programs_6 6, programs_7 7,
    programs_8 8, programs_9 9, programs_10 10, programs_11 11, programs_12 12, programs_13 13, programs_14 14,
    programs_15 15
);
