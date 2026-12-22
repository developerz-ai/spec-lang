//! A check that failed is tried on what broke it before anything new is drawn.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_cache::{Cache, Store, run};
use spec_lang_ident::{Index, Moves};
use spec_lang_ir::load_sources;
use spec_lang_testing::{CheckResult, Config, Status, checks};
use std::path::Path;

const FEW: Config = Config { seed: 0, runs: 20, traces: 20, steps: 10, prefix: 4, jobs: 2, digests: false };

fn cache(name: &str) -> Store {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("again-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    Store::On(Cache::at(&dir))
}

/// The one check of a program.
fn check(text: &str, config: Config, store: &Store) -> CheckResult {
    let p = load_sources(vec![("m".into(), "m.slg".into(), text.into())]).unwrap_or_else(|e| panic!("{}", e.render()));
    let p = spec_lang_check::check(p).unwrap_or_else(|e| panic!("{:?}", e.errors));
    let index = Index::of(&p.prog, &Moves::default());
    let mut checks = run(&p, &index, &checks(&p.prog), config, store).report.checks;
    assert_eq!(checks.len(), 1);
    checks.pop().unwrap()
}

/// All that a report says.
fn said(c: &CheckResult) -> String {
    format!("{:?} {} {:?}", c.status, c.evidence, c.diag)
}

fn has_note(c: &CheckResult, start: &str) -> bool {
    c.diag.iter().flat_map(|d| &d.notes).any(|n| n.starts_with(start))
}

/// Wrong for about one case in forty, so twenty runs find one under some seeds.
fn rare(wrong: &str) -> String {
    format!("test holds(n: 0..=9999, m: 0..=9) = {{ assert {wrong}; }}")
}

const WRONG: &str = "n < 7 or n mod 40 != 7 or m > 8";

/// A seed that finds the mistake, and one that does not.
fn seeds() -> (u64, u64) {
    let finds = |seed: &u64| check(&rare(WRONG), Config { seed: *seed, ..FEW }, &Store::Off).status == Status::Fail;
    ((0..99).find(finds).unwrap(), (0..99).find(|s| !finds(s)).unwrap())
}

#[test]
fn the_same_failure_is_said_in_the_same_words() {
    let programs = [
        rare("n < 5000"),
        "state k: Int = 0;\nrule up() = { k = k + 1; }\nlaw low(t: Trace[up]) = t.states.all(w => w.k < 3);".into(),
    ];
    for (i, text) in programs.iter().enumerate() {
        let store = cache(&format!("same-{i}"));
        let fresh = said(&check(text, FEW, &Store::Off));
        assert_eq!(said(&check(text, FEW, &store)), fresh);
        assert_eq!(said(&check(text, FEW, &store)), fresh);
        assert_eq!(said(&check(text, Config { jobs: 1, ..FEW }, &store)), fresh);
    }
}

#[test]
fn what_was_found_once_is_not_lost_to_another_seed_or_an_edit() {
    let (finds, misses) = seeds();
    let store = cache("found");
    let first = check(&rare(WRONG), Config { seed: finds, ..FEW }, &store);
    assert!(has_note(&first, "run "), "{first:?}");
    let other = Config { seed: misses, ..FEW };
    let again = check(&rare(WRONG), other, &store);
    assert!(again.status == Status::Fail && has_note(&again, "kept from an earlier run: run "), "{again:?}");
    assert_eq!(said(&check(&rare(WRONG), other, &store)), said(&again), "it is now this run's own");
    // An edit that does not help, then one that does: then all is drawn anew.
    let edited = check(&rare("n < 7 or n mod 40 != 7 or m > 7"), other, &store);
    assert!(edited.status == Status::Fail && has_note(&edited, "kept from an earlier run: run "), "{edited:?}");
    let fixed = check(&rare("n < 7 or n mod 40 != 7 or m >= 0"), other, &store);
    assert_eq!((fixed.status, fixed.diag), (Status::Pass, None));
}

/// The smallest case of the program that is wrong now, not of the one it was found in.
#[test]
fn it_is_made_smaller_on_the_program_as_it_is() {
    let store = cache("smaller");
    assert!(has_note(&check(&rare("n < 500"), FEW, &store), "counterexample: holds(n: 500, m: 0)"));
    assert!(has_note(&check(&rare("n < 20"), FEW, &store), "counterexample: holds(n: 20, m: 0)"));
}

/// What fits no parameter any more is no counterexample.
#[test]
fn a_case_of_other_types_is_not_tried() {
    let store = cache("types");
    assert_eq!(check(&rare("n < 500"), FEW, &store).status, Status::Fail);
    for text in [
        "test holds(n: 0..=99, m: 0..=9) = { assert n < 500; }",
        "test holds(n: 0..=9999) = { assert n >= 0; }",
        "test holds(n: Text, m: 0..=9) = { assert n == n; }",
        "type N(of: Int);\ntest holds(n: N, m: 0..=9) = { assert n.of == n.of; }",
    ] {
        let c = check(text, FEW, &store);
        assert_eq!(c.status, Status::Pass, "{text}: {:?}", c.diag);
    }
}
