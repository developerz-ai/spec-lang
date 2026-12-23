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
    let paths = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path());
    let paths = paths.filter(|p| p.extension().is_some_and(|e| e == "json"));
    let json = |p: PathBuf| Json::parse(&std::fs::read_to_string(p).unwrap()).unwrap();
    paths.map(|p| vectors::world(&json(p)).unwrap_or_else(|e| panic!("{e}"))).collect()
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

/// The same programs as source: the front end and the lowering make of them what the model says. A program with a form
/// that one of the two refuses is named here, and leaves the list with that form.
#[test]
fn every_program_ends_the_same_from_its_source() {
    const REFUSED: &[&str] =
        &["blocks", "budget", "chance", "faults", "flows", "outside", "retry", "tasks", "ties", "timers"];
    let wanted = digests(&vectors().join("digests.tsv"));
    let libs = LibPath { dirs: vec![vectors().join("libs")], ..LibPath::default() };
    let (mut refused, mut wrong, mut asked) = (Vec::new(), Vec::new(), 0);
    let paths = std::fs::read_dir(vectors().join("world")).unwrap().map(|e| e.unwrap().path());
    let mut paths: Vec<PathBuf> = paths.filter(|p| p.extension().is_some_and(|e| e == "slg")).collect();
    paths.sort();
    for path in paths {
        let name = path.file_stem().unwrap().to_str().unwrap().to_string();
        let source = (name.clone(), format!("{name}.slg"), std::fs::read_to_string(&path).unwrap());
        let program = load_sources_with(vec![source], &libs).map_err(|f| f.errors);
        match program.and_then(Checked::typed).and_then(|p| lower(&p)) {
            Ok(lir) => {
                let (more, checks) = judged(&lir, &wanted);
                wrong.extend(more);
                asked += checks;
            }
            Err(ds) => {
                assert!(ds.iter().all(|d| d.code == "E-UNSUPPORTED"), "{name}: {ds:?}");
                refused.push(name);
            }
        }
    }
    assert!(wrong.is_empty(), "{} of {asked}\n{}", wrong.len(), wrong.join("\n"));
    assert_eq!(refused, REFUSED);
}
