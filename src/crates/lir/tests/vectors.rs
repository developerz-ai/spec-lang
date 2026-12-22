//! The vectors of `README.md`, "The world": written by `vectors/write.py` from a model that shares no code with this one.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_syntax::{FileId, parse_file};
use spec_lang_world::{Rng, seed_for};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::str::FromStr;

fn vectors(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("vectors").join(name)
}

fn read(name: &str) -> String {
    std::fs::read_to_string(vectors(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn number<T: FromStr>(text: &str) -> T {
    text.parse().unwrap_or_else(|_| panic!("no number: {text:?}"))
}

/// What this side says of a line of `draws.tsv`; `None` for a function that it does not have.
fn drawn(function: &str, args: &[&str]) -> Option<String> {
    let mut rng = Rng::new(args[0].parse().unwrap_or(0));
    Some(match function {
        "word" => (0..=number::<u32>(args[1])).map(|_| rng.next_u64()).last()?.to_string(),
        "seed_for" => seed_for(number(args[0]), args[1], number(args[2])).to_string(),
        "between" => rng.between(number(args[1]), number(args[2])).to_string(),
        _ => return None,
    })
}

#[test]
fn draws_are_those_of_the_model() {
    let text = read("draws.tsv");
    let mut checked = BTreeSet::new();
    for line in text.lines() {
        let mut fields: Vec<&str> = line.split('\t').collect();
        let (function, result) = (fields.remove(0), fields.pop().unwrap());
        if let Some(ours) = drawn(function, &fields) {
            assert_eq!(ours, result, "{line}");
            checked.insert(function);
        }
    }
    assert_eq!(checked, BTreeSet::from(["between", "seed_for", "word"]));
}

/// Every test and law of every program has one line of `digests.tsv`, and no other name has.
#[test]
fn every_check_has_its_digest() {
    let mut checks = Vec::new();
    for entry in std::fs::read_dir(vectors("world")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "slg") {
            continue;
        }
        let (module, text) = (path.file_stem().unwrap().to_str().unwrap(), std::fs::read_to_string(&path).unwrap());
        let file = parse_file(FileId(0), &text).unwrap_or_else(|e| panic!("{module}: {e:?}"));
        let named = file.decls.iter().filter(|d| ["test", "law"].contains(&d.kind.dotted().as_str()));
        checks.extend(named.map(|d| format!("{module}.{}", d.name.name)));
    }
    let digests = read("digests.tsv");
    let mut named: Vec<&str> = digests.lines().map(|l| l.split_once('\t').unwrap().0).collect();
    checks.sort_unstable();
    named.sort_unstable();
    assert_eq!(checks, named);
}
