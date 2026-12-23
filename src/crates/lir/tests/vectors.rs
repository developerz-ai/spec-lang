//! The vectors of `README.md`, "The world": written by `vectors/write.py` from a model that shares no code with this one.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_lir::{DTy, eval, values};
use spec_lang_syntax::{FileId, parse_file};
use spec_lang_world::choice::{self, Kind, View};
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

/// The numbers of a list, `1,2,3`.
fn all<T: FromStr>(text: &str) -> Vec<T> {
    text.split(',').filter(|n| !n.is_empty()).map(number).collect()
}

/// What this side says of a line of `draws.tsv`; `None` for a function that it has no name for: `id`, `every` and `tick`
/// are parts of the kernel, which `tests/world.rs` judges whole.
fn drawn(function: &str, args: &[&str]) -> Option<String> {
    let mut rng = Rng::new(args[0].parse().unwrap_or(0));
    Some(match function {
        "word" => (0..=number::<u32>(args[1])).map(|_| rng.next_u64()).last()?.to_string(),
        "seed_for" => seed_for(number(args[0]), args[1], number(args[2])).to_string(),
        "between" => rng.between(number(args[1]), number(args[2])).to_string(),
        "one_of" => choice::one_of(&mut rng, number(args[1])).to_string(),
        "duration" => choice::length(&mut rng, &all(args[1])).to_string(),
        "choice" => {
            let n = |i: usize| number::<u32>(args[i]);
            let view = View { calls: n(1) > 0, ready: n(2), timed: n(3) > 0, again: n(4), crash: n(5) > 0 };
            match choice::draw(&mut rng, &view) {
                None => "none".into(),
                Some(Kind::Call) => "call 0".into(),
                Some(Kind::Ready(n)) => format!("ready {n}"),
                Some(Kind::Advance) => "advance 0".into(),
                Some(Kind::Again(n)) => format!("again {n}"),
                Some(Kind::Crash) => "crash 0".into(),
            }
        }
        _ => return None,
    })
}

#[test]
fn draws_are_those_of_the_model() {
    let text = read("draws.tsv");
    let (mut checked, mut left) = (BTreeSet::new(), BTreeSet::new());
    for line in text.lines() {
        let mut fields: Vec<&str> = line.split('\t').collect();
        let (function, result) = (fields.remove(0), fields.pop().unwrap());
        if let Some(ours) = drawn(function, &fields) {
            assert_eq!(ours, result, "{line}");
            checked.insert(function);
        } else {
            left.insert(function);
        }
    }
    assert_eq!(checked, BTreeSet::from(["between", "choice", "duration", "one_of", "seed_for", "word"]));
    assert_eq!(left, BTreeSet::from(["every", "id", "tick"]));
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

#[test]
fn every_line_of_the_values_is_a_check_of_the_program_made_of_them() {
    let text = read("values.tsv");
    let (lir, ends) = values::program(&text).unwrap();
    let asked: BTreeSet<&str> = ends.iter().map(|e| e.line).collect();
    let missed: Vec<&str> = text.lines().filter(|l| !asked.contains(l)).collect();
    assert!(missed.is_empty(), "{missed:?}");
    assert_eq!(lir.checks.len(), ends.len());
    for (lir, ends) in [values::named(), values::declared().unwrap(), values::arrays(), values::bodies()] {
        assert!(!ends.is_empty() && lir.checks.len() == ends.len());
    }
}

/// How the evaluator ends each check of `lir`: `None` for a pass, else the code of what stopped it.
fn ends(lir: &spec_lang_lir::Lir) -> Vec<(String, Option<&'static str>)> {
    let outcomes = eval::run_all(lir, eval::Config::default());
    let code = |c: &eval::CheckOutcome| match c.status {
        eval::Status::Pass => None,
        _ => Some(c.diag.as_ref().map_or("no reason", |d| d.code)),
    };
    outcomes.iter().map(|c| (c.name.clone(), code(c))).collect()
}

#[test]
fn the_evaluator_gives_what_every_line_of_the_values_says() {
    let text = read("values.tsv");
    let (mut lir, wanted) = values::program(&text).unwrap();
    // The program has no declared type for a number that nobody rounds. What a declared type asks is not asked here.
    for p in lir.fns.iter_mut().flat_map(|f| &mut f.params) {
        p.check = DTy::Unchecked(Box::new(p.ty.clone()));
    }
    let ours = ends(&lir);
    assert_eq!(ours.len(), wanted.len());
    let wrong: Vec<String> = ours
        .iter()
        .zip(&wanted)
        .filter(|((name, end), want)| *name != want.check || *end != want.stops)
        .map(|((name, end), want)| format!("{name}: {end:?} on `{}`", want.line))
        .collect();
    assert!(wrong.is_empty(), "{} of {}:\n{}", wrong.len(), wanted.len(), wrong.join("\n"));
}
