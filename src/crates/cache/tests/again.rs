//! A check that failed is tried on what broke it before anything new is drawn.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_cache::{Cache, Store, run};
use spec_lang_ident::{Index, Moves};
use spec_lang_ir::load_sources;
use spec_lang_testing::{CheckResult, Config, Status, checks};
use std::path::Path;

const FEW: Config = Config {
    seed: 0,
    runs: 20,
    traces: 20,
    steps: 10,
    prefix: 4,
    reached_only: false,
    verdict_only: false,
    jobs: 2,
    closures_after: Some(12),
    kept: 256 << 20,
    digests: false,
};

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
        let first = check(text, FEW, &store);
        assert_eq!(said(&check(text, FEW, &store)), said(&first));
        assert_eq!(said(&check(text, Config { jobs: 1, ..FEW }, &store)), said(&first));
        // Without a cache there is one thing less to say: the handle of the case.
        let mut unnamed = first;
        let d = unnamed.diag.as_mut().unwrap();
        let handle = d.counterexample.as_mut().and_then(|c| std::mem::take(&mut c.replay).handle().map(str::to_string));
        let handle = handle.or_else(|| d.notes.pop()).unwrap();
        assert!(handle.contains("c:"), "{handle}");
        assert_eq!(said(&unnamed), said(&check(text, FEW, &Store::Off)));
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
    let fixed = check(&rare("n < 7 or n mod 40 != 7 or m + n >= 0"), other, &store);
    assert_eq!((fixed.status, fixed.diag), (Status::Pass, None));
}

/// The smallest case of the program that is wrong now, not of the one it was found in.
#[test]
fn it_is_made_smaller_on_the_program_as_it_is() {
    let store = cache("smaller");
    assert!(has_note(&check(&rare("n < 500"), FEW, &store), "counterexample: holds(n: 500, m: 0)"));
    assert!(has_note(&check(&rare("n < 20"), FEW, &store), "counterexample: holds(n: 20, m: 0)"));
}

const TANK: &str = "state level: Int = 0;
@guard(level + by <= LIMIT else Full)
rule fill(by: 0..=9) = { level = level + by; }
rule drain() = { level = 0; }
law fits(t: Trace[fill | drain]) = t.states.all(w => w.level <= MOST);
";

/// A trace of a law is run again like any case: broken as before, broken otherwise after an edit, mended, and another
/// thing altogether when its rules or its states are others.
#[test]
fn a_trace_is_tried_on_what_the_program_is_now() {
    let tank = |limit: &str, most: &str| TANK.replace("LIMIT", limit).replace("MOST", most);
    // One short trace from the initial world: nothing is found but what is kept.
    let blind = Config { traces: 1, steps: 1, prefix: 0, ..FEW };
    let store = cache("trace");
    let first = check(&tank("30", "20"), FEW, &store);
    assert!(first.status == Status::Fail && has_note(&first, "trace "), "{first:?}");
    let edited = tank("25", "20");
    assert_eq!(check(&edited, blind, &Store::Off).status, Status::Pass);
    let again = check(&edited, blind, &store);
    assert!(again.status == Status::Fail && has_note(&again, "kept from an earlier run: trace "), "{again:?}");
    assert_eq!(said(&check(&edited, blind, &store)), said(&again));
    for other in [
        tank("20", "20"),
        tank("25", "20").replace("0..=9", "0..=3").replace("level = 0", "level = 1"),
        tank("25", "20").replace("fill", "pour"),
        tank("25", "20").replace("level", "depth"),
        tank("25", "20").replace("Trace[fill | drain]", "Trace[drain]"),
    ] {
        let fresh = check(&other, blind, &Store::Off);
        let kept = check(&other, blind, &store);
        if kept.status != fresh.status {
            assert!(has_note(&kept, "kept from an earlier run: "), "{other}");
        }
        assert_eq!(check(&other, blind, &store).status, kept.status);
    }
    assert_eq!(check(&tank("20", "20"), FEW, &store).status, Status::Pass);
}

/// A start the laws rule out now is where no trace starts.
#[test]
fn a_start_that_is_ruled_out_is_not_tried() {
    let text = |more: &str| {
        format!(
            "state a: 0..=99 = 0;\nrule up(by: 0..=9) = {{ if a + by < 50 {{ a = a + by; }} }}\nlaw small(t: Trace[up]) = t.steps.all(s => s.after.a < 60);\n{more}"
        )
    };
    let only = |text: &str, store: &Store| {
        let p =
            load_sources(vec![("m".into(), "m.slg".into(), text.into())]).unwrap_or_else(|e| panic!("{}", e.render()));
        let p = spec_lang_check::check(p).unwrap_or_else(|e| panic!("{:?}", e.errors));
        let index = Index::of(&p.prog, &Moves::default());
        run(&p, &index, &checks(&p.prog)[..1], FEW, store).report.checks.remove(0)
    };
    let store = cache("start");
    let open = only(&text(""), &store);
    assert_eq!(open.status, Status::Fail, "a drawn start of 60 and more");
    let closed = text("law under_fifty(t: Trace[up]) = t.states.all(w => w.a < 50);");
    assert_eq!(only(&closed, &store).status, Status::Pass);
    assert_eq!(only(&closed, &Store::Off).status, Status::Pass);
}

/// What fits no parameter any more is no counterexample.
#[test]
fn a_case_of_other_types_is_not_tried() {
    let store = cache("types");
    assert_eq!(check(&rare("n < 500"), FEW, &store).status, Status::Fail);
    for text in [
        "test holds(n: 0..=99, m: 0..=9) = { assert n + m < 500; }",
        "test holds(n: 0..=9999) = { assert n + 1 > 0; }",
        "test holds(n: Text, m: 0..=9) = { assert \"{n}\" == n; }",
        "type N(of: Int);\ntest holds(n: N, m: 0..=9) = { assert N(n.of) == n; }",
    ] {
        let c = check(text, FEW, &store);
        assert_eq!(c.status, Status::Pass, "{text}: {:?}", c.diag);
    }
}

/// What an old case came to is not what the check came to: its draws met the premise, or nothing did.
#[test]
fn an_old_case_meets_no_premise() {
    let rare = |then: &str| format!("test seldom(n: 0..=99999) = {{ assert n * n mod 4999 == 5 implies {then}; }}");
    let store = cache("premise");
    let many = Config { runs: 30_000, jobs: 4, ..FEW };
    assert_eq!(check(&rare("n < 0"), many, &store).status, Status::Fail, "some draw meets it");
    let few = Config { runs: 3, ..FEW };
    let (kept, fresh) = (check(&rare("n > 0"), few, &store), check(&rare("n > 0"), few, &Store::Off));
    assert_eq!((kept.status, &kept.unmet), (Status::Pass, &vec![0]));
    assert_eq!(kept.unmet, fresh.unmet);
}
