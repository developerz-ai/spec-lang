//! The evaluator says of every program of `vectors/world` what the model says of it (`README.md`, The world): each step
//! of each test, and by its digest the whole of each test and the first trace of each law.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_lir::eval::{Config, run_all};
use spec_lang_lir::vectors;
use spec_lang_lir::{CheckKind, Lir};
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

#[test]
fn every_check_ends_as_the_model_says() {
    let (dir, file) = world();
    let wanted = digests(&file);
    let seeds: BTreeSet<u64> = wanted.keys().map(|(seed, _)| *seed).collect();
    let (mut wrong, mut checked) = (Vec::new(), 0);
    for lir in programs(&dir) {
        for seed in &seeds {
            for c in run_all(&lir, Config { seed: *seed, traces: 1, digests: true, ..Config::default() }) {
                // What a test of a file says it gives is of seed 0.
                if *seed > 0 && c.diag.as_ref().is_some_and(|d| ["F-TEST", "F-BLOCKED"].contains(&d.code)) {
                    continue;
                }
                checked += 1;
                let got = match (&c.digest, &c.diag) {
                    (Some(digest), None) => digest.to_string(),
                    (_, Some(d)) => format!("fail {}", d.code),
                    (None, None) => "nothing".to_string(),
                };
                let want = &wanted[&(*seed, c.name.clone())];
                if got != *want {
                    let why = c.diag.map(|d| format!(": {} {:?} {:?}", d.message, d.expected, d.found));
                    wrong.push(format!("{} of seed {seed}: {want}, not {got}{}", c.name, why.unwrap_or_default()));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} of {checked}\n{}", wrong.len(), wrong.join("\n"));
    assert!(seeds.len() > 1 || checked == wanted.len(), "{checked} of {}", wanted.len());
}
