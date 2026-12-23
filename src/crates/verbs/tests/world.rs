//! What waits, falls due, comes twice or is drawn does in the engine what `crates/lir/README.md`, "The world", says: every
//! check of `lir/vectors/world` and `ahead` ends as `digests.tsv` has it, which another program wrote from the text alone.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_testing::{Config, Kind, Status, run_all};
use spec_lang_verbs::{Overlay, Project};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn vectors() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../lir/vectors")
}

/// Each check of `program` and how it ended: what it is, and its digest or `fail CODE`.
fn ended(program: &Path, traces: u32) -> BTreeMap<String, (Kind, String)> {
    let project = Project::open(program).unwrap();
    let loaded = project.check(&Overlay::new());
    let loaded = loaded.unwrap_or_else(|s| panic!("{}: {:?}", program.display(), s.errors()));
    let checks = run_all(&loaded.program, Config { digests: true, traces, ..Config::default() }).checks;
    let ends = checks.into_iter().map(|c| {
        let code = c.diag.as_ref().map_or("without a word".to_string(), |d| d.code.to_string());
        let end = match (c.status, c.digest) {
            (Status::Pass, Some(digest)) => digest.to_string(),
            _ => format!("fail {code}"),
        };
        (c.decl.clone(), (c.kind, end))
    });
    ends.collect()
}

fn programs() -> Vec<(String, PathBuf)> {
    let files = ["world", "ahead"].into_iter().flat_map(|dir| std::fs::read_dir(vectors().join(dir)).unwrap());
    let files = files.map(|e| e.unwrap().path());
    let mut all: Vec<PathBuf> = files.filter(|p| p.extension().is_some_and(|x| x == "slg")).collect();
    all.sort();
    all.into_iter().map(|p| (p.file_stem().unwrap().to_string_lossy().into_owned(), p)).collect()
}

#[test]
fn every_check_ends_as_the_text_says() {
    let text = ["digests.tsv", "ahead/digests.tsv"].map(|file| std::fs::read_to_string(vectors().join(file)).unwrap());
    let text = text.concat();
    let mut said: BTreeMap<&str, BTreeMap<String, String>> = BTreeMap::new();
    for line in text.lines() {
        let (check, end) = line.split_once('\t').unwrap();
        said.entry(check.split_once('.').unwrap().0).or_default().insert(check.into(), end.into());
    }
    // A law whose trace has a task that calls out is asked of planned faults too, and its digest is of those as well.
    let planned = std::fs::read_to_string(vectors().join("planned.tsv")).unwrap();
    for line in planned.lines() {
        let [check, _, end] = line.split('\t').collect::<Vec<_>>()[..] else { panic!("{line}") };
        let of = said.get_mut(check.split_once('.').unwrap().0).unwrap();
        assert!(of.insert(check.into(), end.into()).is_some(), "{check} has no line in digests.tsv");
    }
    for (name, path) in programs() {
        let said = said.remove(name.as_str()).unwrap_or_else(|| panic!("{name} has no line in digests.tsv"));
        let found: BTreeMap<_, _> = ended(&path, 1).into_iter().map(|(check, (_, end))| (check, end)).collect();
        assert_eq!(found, said, "{name}");
    }
    assert_eq!(said, BTreeMap::new(), "of no program");
}

/// Every law of them holds, whatever is drawn.
#[test]
fn the_laws_hold_in_many_traces() {
    for (name, path) in programs() {
        let laws = ended(&path, 50).into_iter().filter(|(_, (kind, _))| *kind == Kind::Law);
        let broken = laws.filter(|(_, (_, end))| end.starts_with("fail F-"));
        assert_eq!(broken.collect::<Vec<_>>(), [], "{name}");
    }
}
