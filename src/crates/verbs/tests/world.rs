//! What waits, falls due, comes twice or is drawn does in the engine what `crates/lir/README.md`, "The world", says: every
//! check of `lir/vectors/world` ends as `digests.tsv` has it, which another program wrote from the text alone.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_testing::{Config, Evidence, Status, run_all};
use spec_lang_verbs::{Overlay, Project};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The programs with a form that the engine refuses. One that it takes does not belong here.
const REFUSED: [&str; 2] = ["chance", "faults"];

/// How a law ended that held also where a fault was planned (`crates/lir/README.md`, Planned faults). Its digest is of
/// those traces too, and the vectors have the first drawn one alone: there is nothing to compare it with.
const HELD: &str = "held with planned faults";

fn vectors() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../lir/vectors")
}

/// Each check of `program` and how it ended: its digest, [`HELD`], or `fail CODE`.
fn ended(program: &Path, traces: u32) -> Result<BTreeMap<String, String>, Vec<String>> {
    let project = Project::open(program).unwrap();
    let loaded = project.check(&Overlay::new());
    let loaded = loaded.map_err(|s| s.errors().iter().map(|d| d.code.to_string()).collect::<Vec<_>>())?;
    let checks = run_all(&loaded.program, Config { digests: true, traces, ..Config::default() }).checks;
    let ends = checks.into_iter().map(|c| {
        let code = c.diag.as_ref().map_or("without a word".to_string(), |d| d.code.to_string());
        let planned = matches!(&c.evidence, Evidence::Traces(t) if t.faults > 0);
        let end = match (c.status, c.digest) {
            (Status::Pass, Some(_)) if planned => HELD.to_string(),
            (Status::Pass, Some(digest)) => digest.to_string(),
            _ => format!("fail {code}"),
        };
        (c.decl.clone(), end)
    });
    Ok(ends.collect())
}

fn programs() -> Vec<(String, PathBuf)> {
    let files = std::fs::read_dir(vectors().join("world")).unwrap().map(|e| e.unwrap().path());
    let mut all: Vec<PathBuf> = files.filter(|p| p.extension().is_some_and(|x| x == "slg")).collect();
    all.sort();
    all.into_iter().map(|p| (p.file_stem().unwrap().to_string_lossy().into_owned(), p)).collect()
}

#[test]
fn every_check_ends_as_the_text_says() {
    let text = std::fs::read_to_string(vectors().join("digests.tsv")).unwrap();
    let mut said: BTreeMap<&str, BTreeMap<String, String>> = BTreeMap::new();
    for line in text.lines() {
        let (check, end) = line.split_once('\t').unwrap();
        said.entry(check.split_once('.').unwrap().0).or_default().insert(check.into(), end.into());
    }
    let mut held = BTreeSet::new();
    for (name, path) in programs() {
        match ended(&path, 1) {
            Ok(found) => {
                let said = said.get_mut(name.as_str()).unwrap();
                for (law, _) in found.iter().filter(|(_, end)| *end == HELD) {
                    let digest = said.insert(law.clone(), HELD.to_string());
                    assert!(digest.is_some_and(|d| !d.starts_with("fail")), "{law}");
                    held.insert(name.clone());
                }
                assert_eq!(&found, said, "{name}");
            }
            Err(codes) => {
                assert!(REFUSED.contains(&name.as_str()), "{name}: {codes:?}");
                assert!(codes.iter().all(|c| c == "E-UNSUPPORTED"), "{name}: {codes:?}");
            }
        }
        assert!(said.remove(name.as_str()).is_some(), "{name} has no line in digests.tsv");
    }
    assert_eq!(said, BTreeMap::new(), "of no program");
    // Those with a law whose traces have a task that calls out.
    assert_eq!(held.iter().map(String::as_str).collect::<Vec<_>>(), ["outside"]);
}

/// Every law of them holds, whatever is drawn.
#[test]
fn the_laws_hold_in_many_traces() {
    for (name, path) in programs().into_iter().filter(|(name, _)| !REFUSED.contains(&name.as_str())) {
        let broken = ended(&path, 50).unwrap().into_iter().filter(|(_, end)| end.starts_with("fail F-"));
        assert_eq!(broken.collect::<Vec<_>>(), [], "{name}");
    }
}
