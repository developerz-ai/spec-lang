//! What is printed for the programs of `lir/vectors/world`, built and run: each step of each test, and by its digest the
//! whole of each test and the first trace of each law, is what the model says. `LIR_WORLD=<dir>` names a folder that
//! `lir/vectors/wild.py` wrote instead.

#![allow(clippy::panic, clippy::expect_used)]

mod support;

use spec_lang_emit_rust::PRINTER;
use spec_lang_lir::{Lir, Printer, vectors};
use spec_lang_wire::Json;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use support::{cargo, field, laid};

/// The programs, by name.
fn programs(dir: &Path) -> BTreeMap<String, Lir> {
    let mut found = BTreeMap::new();
    for entry in std::fs::read_dir(dir).expect("the vectors") {
        let path = entry.expect("a file").path();
        if path.extension().is_some_and(|e| e == "json") {
            let text = std::fs::read_to_string(&path).expect("a text");
            let json = Json::parse(&text).unwrap_or_else(|e| panic!("{}: {e:?}", path.display()));
            let lir = vectors::world(&json).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            found.insert(path.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_string(), lir);
        }
    }
    found
}

/// How each check ends, by seed and name: `[<seed> TAB] <check> TAB <digest>` a line.
fn wanted(file: &Path) -> BTreeMap<(u64, String), String> {
    let text = std::fs::read_to_string(file).expect("the digests");
    let row = |line: &str| match line.split('\t').collect::<Vec<_>>()[..] {
        [name, end] => ((0, name.to_string()), end.to_string()),
        [seed, name, end] => ((seed.parse().expect("a seed"), name.to_string()), end.to_string()),
        _ => panic!("no digest: {line}"),
    };
    text.lines().map(row).collect()
}

/// The digest of a check, or `fail <code>` with what it says.
fn end(line: &str) -> (String, String) {
    let said = |key| field(line, key).unwrap_or_default();
    match field(line, "digest") {
        Some(digest) => (digest, String::new()),
        None => (format!("fail {}", said("code")), format!(": {}", said("message"))),
    }
}

#[test]
fn every_check_ends_as_the_model_says() {
    let vectors = Path::new(env!("CARGO_MANIFEST_DIR")).join("../lir/vectors");
    let wild = std::env::var_os("LIR_WORLD").map(PathBuf::from);
    let (world, file) = match &wild {
        Some(dir) => (dir.clone(), dir.join("digests.tsv")),
        None => (vectors.join("world"), vectors.join("digests.tsv")),
    };
    let (programs, wanted) = (programs(&world), wanted(&file));
    let batch: Vec<(&str, &Lir)> = programs.iter().map(|(name, lir)| (name.as_str(), lir)).collect();
    let files = PRINTER.batch(&batch).unwrap_or_else(|ds| panic!("{ds:?}"));
    let dir = laid(if wild.is_some() { "wild" } else { "world" }, files);
    cargo(&dir, &["build", "--workspace"]);

    let seeds: BTreeSet<u64> = wanted.keys().map(|(seed, _)| *seed).collect();
    let (mut wrong, mut checked) = (Vec::new(), 0);
    for (name, _) in &batch {
        for seed in &seeds {
            let mut run = Command::new(dir.join(format!("target/debug/program-{name}")));
            let out = run.args(["--traces", "1", "--seed", &seed.to_string()]).output().expect("the checks");
            for line in String::from_utf8_lossy(&out.stdout).lines() {
                let (end, why) = end(line);
                // What a test of a file says it gives is of seed 0.
                if *seed > 0 && ["fail F-TEST", "fail F-BLOCKED"].contains(&end.as_str()) {
                    continue;
                }
                checked += 1;
                let check = field(line, "check").unwrap_or_default();
                let want = wanted.get(&(*seed, check.clone())).map_or("nothing", String::as_str);
                if want != end {
                    wrong.push(format!("{check} of seed {seed}: {want}, not {end}{why}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} of {checked}:\n{}", wrong.len(), wrong.join("\n"));
    assert!(seeds.len() > 1 || checked == wanted.len(), "{checked} of {}", wanted.len());
}

#[test]
fn an_app_in_which_something_waits_is_refused() {
    let world = Path::new(env!("CARGO_MANIFEST_DIR")).join("../lir/vectors/world");
    let (_, lir) = programs(&world).into_iter().next().expect("a program");
    let said = PRINTER.app(&lir, "none").err().unwrap_or_default();
    assert_eq!(said.iter().map(|d| d.code).collect::<Vec<_>>(), ["E-UNSUPPORTED"]);
    assert!(said.iter().all(|d| d.message.contains("something waits")), "{said:?}");
}
