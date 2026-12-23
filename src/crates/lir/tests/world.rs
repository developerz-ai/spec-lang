//! The evaluator says of every program of `vectors/world` what the model says of it (`README.md`, The world): each step
//! of each test, and by its digest the whole of each test and the first trace of each law.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_ir::{LibPath, load_sources_with};
use spec_lang_lir::eval::{Config, run_all};
use spec_lang_lir::{CheckKind, Lir, lower, vectors};
use spec_lang_types::Checked;
use spec_lang_wire::Json;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

fn vectors() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("vectors")
}

/// `vectors/world`, or a directory that `vectors/wild.py` wrote.
fn world() -> (PathBuf, PathBuf) {
    match std::env::var_os("LIR_WORLD") {
        Some(dir) => (PathBuf::from(&dir), PathBuf::from(dir).join("digests.tsv")),
        None => (vectors().join("world"), vectors().join("digests.tsv")),
    }
}

fn programs(dir: &Path) -> Vec<Lir> {
    made(dir).into_iter().map(|lir| lir.unwrap_or_else(|e| panic!("{e}"))).collect()
}

/// The LIR of each program, or why there is none.
fn made(dir: &Path) -> Vec<Result<Lir, String>> {
    let paths = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path());
    let paths = paths.filter(|p| p.extension().is_some_and(|e| e == "json"));
    let json = |p: PathBuf| Json::parse(&std::fs::read_to_string(p).unwrap()).unwrap();
    paths.map(|p| vectors::world(&json(p))).collect()
}

/// By seed and name.
fn digests(file: &Path) -> BTreeMap<(u64, String), String> {
    let text = std::fs::read_to_string(file).unwrap();
    let row = |l: &str| match l.split('\t').collect::<Vec<_>>()[..] {
        [name, digest] => ((0, name.to_string()), digest.to_string()),
        [seed, name, digest] => ((seed.parse().unwrap(), name.to_string()), digest.to_string()),
        _ => panic!("no digest: {l}"),
    };
    text.lines().map(row).collect()
}

/// The first trace of a law starts where calls have led. Others start in a drawn world. A drawn program may leave the range
/// of a parameter there, so this asks those of `vectors/world` only.
#[test]
fn every_law_holds_in_many_traces() {
    let config = Config { traces: 50, ..Config::default() };
    let ended = programs(&vectors().join("world")).into_iter().flat_map(|lir| run_all(&lir, config));
    let (broken, held): (Vec<_>, Vec<_>) = ended.filter(|c| c.kind == CheckKind::Law).partition(|c| c.diag.is_some());
    let broken: Vec<_> = broken.iter().map(|c| format!("{}: {:?}", c.name, c.diag)).collect();
    assert!(broken.is_empty(), "{}", broken.join("\n"));
    assert!(held.len() > 50, "{}", held.len());
}

/// What ends otherwise than `wanted` says, and how many checks were asked.
fn judged(lir: &Lir, wanted: &BTreeMap<(u64, String), String>) -> (Vec<String>, usize) {
    let seeds: BTreeSet<u64> = wanted.keys().map(|(seed, _)| *seed).collect();
    let (mut wrong, mut asked) = (Vec::new(), 0);
    for seed in seeds {
        for c in run_all(lir, Config { seed, traces: 1, digests: true, ..Config::default() }) {
            // What a test of a file says it gives is of seed 0.
            if seed > 0 && c.diag.as_ref().is_some_and(|d| ["F-TEST", "F-BLOCKED"].contains(&d.code)) {
                continue;
            }
            asked += 1;
            let got = match (&c.digest, &c.diag) {
                (Some(digest), None) => digest.to_string(),
                (_, Some(d)) => format!("fail {}", d.code),
                (None, None) => "nothing".to_string(),
            };
            let want = &wanted[&(seed, c.name.clone())];
            if got != *want {
                let why = c.diag.map(|d| format!(": {} {:?} {:?}", d.message, d.expected, d.found));
                wrong.push(format!("{} of seed {seed}: {want}, not {got}{}", c.name, why.unwrap_or_default()));
            }
        }
    }
    (wrong, asked)
}

#[test]
fn every_check_ends_as_the_model_says() {
    let (dir, file) = world();
    let wanted = digests(&file);
    let (mut wrong, mut asked) = (Vec::new(), 0);
    for lir in programs(&dir) {
        let (more, checks) = judged(&lir, &wanted);
        wrong.extend(more);
        asked += checks;
    }
    assert!(wrong.is_empty(), "{} of {asked}\n{}", wrong.len(), wrong.join("\n"));
    assert!(wanted.keys().any(|(seed, _)| *seed > 0) || asked == wanted.len(), "{asked} of {}", wanted.len());
}

/// What the model and the engine do and `expand` has not learned. One that it takes belongs into `vectors/world`.
#[test]
fn what_is_ahead_is_refused_by_name() {
    let ahead = made(&vectors().join("ahead"));
    assert!(!ahead.is_empty());
    for lir in ahead {
        let why = lir.map(|_| ()).unwrap_err();
        assert!(why.contains("E-UNSUPPORTED") && why.contains("a task that has a run of its own"), "{why}");
    }
}

/// The same programs as source: the front end and the lowering make of them what the model says.
#[test]
fn every_program_ends_the_same_from_its_source() {
    let wanted = digests(&vectors().join("digests.tsv"));
    let libs = LibPath { dirs: vec![vectors().join("libs")], ..LibPath::default() };
    let (mut wrong, mut asked) = (Vec::new(), 0);
    let paths = std::fs::read_dir(vectors().join("world")).unwrap().map(|e| e.unwrap().path());
    let mut paths: Vec<PathBuf> = paths.filter(|p| p.extension().is_some_and(|e| e == "slg")).collect();
    paths.sort();
    for path in paths {
        let name = path.file_stem().unwrap().to_str().unwrap().to_string();
        let source = (name.clone(), format!("{name}.slg"), std::fs::read_to_string(&path).unwrap());
        let program = load_sources_with(vec![source], &libs).unwrap_or_else(|f| panic!("{}", f.render()));
        let lir = Checked::typed(program).and_then(|p| lower(&p));
        let mut lir = lir.unwrap_or_else(|ds| panic!("{name}: {ds:?}"));
        // What is said of a law's planned faults stands in a table of its own.
        lir.laws.iter_mut().for_each(|l| l.calls_out.clear());
        let (more, checks) = judged(&lir, &wanted);
        wrong.extend(more);
        asked += checks;
    }
    assert!(wrong.is_empty(), "{} of {asked}\n{}", wrong.len(), wrong.join("\n"));
}

/// A law whose trace has a task that calls out is asked of planned faults too. `planned.tsv` has such a law, what of its
/// trace leads there, and the digest of its first trace and all the planned ones.
#[test]
fn faults_are_planned_as_the_model_says() {
    let text = std::fs::read_to_string(vectors().join("planned.tsv")).unwrap();
    let said = text.lines().map(|l| l.split('\t').collect::<Vec<_>>()).map(|row| (row[0], (row[1], row[2])));
    let mut said: BTreeMap<&str, (&str, &str)> = said.collect();
    let libs = LibPath { dirs: vec![vectors().join("libs")], ..LibPath::default() };
    for name in ["outside", "retry", "tasks"] {
        let text = std::fs::read_to_string(vectors().join(format!("world/{name}.slg"))).unwrap();
        let program = load_sources_with(vec![(name.into(), format!("{name}.slg"), text)], &libs).unwrap();
        let lir = lower(&Checked::typed(program).unwrap()).unwrap();
        let ends = run_all(&lir, Config { traces: 1, digests: true, ..Config::default() });
        for law in lir.laws.iter().filter(|l| !l.calls_out.is_empty()) {
            let leads: Vec<&str> = law.calls_out.iter().map(|r| lir.rule(*r).info.name.as_str()).collect();
            let end = ends.iter().find(|c| c.name == law.info.qualified).and_then(|c| c.digest).map(|d| d.to_string());
            let (names, digest) = said.remove(law.info.qualified.as_str()).unwrap();
            assert_eq!((leads.join(" ").as_str(), end.as_deref()), (names, Some(digest)), "{}", law.info.qualified);
        }
    }
    assert!(said.is_empty(), "not asked: {said:?}");
}
