//! What a check's digest is made of (`scripts/corpus/README.md`, "The digest"), written out line by line for one
//! check of every kind. `lir/tests/digest.rs` holds the LIR's evaluator to the same program.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_ir::load_sources;
use spec_lang_testing::{Config, Runner, Status, plan, run_all};
use spec_lang_types::Checked;
use spec_lang_world::{Digest, Record};
use std::collections::BTreeMap;

const PROGRAM: &str = include_str!("digest.slg");

fn program() -> Checked {
    let loaded = load_sources(vec![("m".into(), "m.slg".into(), PROGRAM.into())]);
    Checked::typed(loaded.unwrap_or_else(|f| panic!("{}", f.render()))).unwrap()
}

/// Few and fixed runs, so that every line can be written down.
fn config() -> Config {
    Config { runs: 2, traces: 1, steps: 2, prefix: 0, digests: true, ..Config::default() }
}

fn of(lines: &[&str]) -> Option<Digest> {
    let mut record = Record::default();
    lines.iter().for_each(|l| record.line(l));
    Some(Digest::from(&record))
}

/// The digest of every check that passes; no other check has one.
fn digests(p: &Checked, cfg: Config) -> BTreeMap<String, Option<Digest>> {
    let checks = run_all(p, cfg).checks;
    assert!(checks.iter().all(|c| c.status == Status::Pass || c.digest.is_none()));
    let passed = checks.into_iter().filter(|c| c.status == Status::Pass);
    passed.map(|c| (format!("{} {}", c.decl, c.label), c.digest)).collect()
}

#[test]
fn a_digest_is_of_the_lines_the_judge_documents() {
    let expected: BTreeMap<String, Option<Digest>> = [
        ("m.next 2 -> 3", of(&["3"])),
        ("m.next 0 -> fail Zero", of(&["fail Zero(0)"])),
        ("m.steps ", of(&["2", "3", "fail Zero(0)", "()", "m.n = 4", "m.note = \"a\\n\""])),
        ("m.quiet ", of(&["2", "m.n = 1", "m.note = \"a\\n\""])),
        // The steps of a `@given` parent are its own; this one starts where they ended.
        ("m.after ", of(&["()", "m.n = 5", "m.note = \"a\\n\""])),
        ("m.row 2 -> 4", of(&["k = 2", "twice = 4", "()", "m.n = 3", "m.note = \"a\\n\"", "4"])),
        ("m.row 9 -> fail Low", of(&["k = 9", "twice = 18", "()", "m.n = 10", "m.note = \"a\\n\"", "fail Low(9)"])),
        ("m.each (k: 3..=3)", of(&[["k = 3", "()", "m.n = 4", "m.note = \"a\\n\""]; 2].concat())),
        ("m.whole (k: 5..=5, twice: 6..=6)", of(&["k = 5", "twice = 6", "k = 5", "twice = 6"])),
        // A law without a parameter saw nothing that is worth a line.
        ("m.once ()", of(&[])),
        (
            "m.grows (t: Trace[two], k: 5..=5)",
            // One trace is judged with eight sets of the law's other parameters.
            of(&[&["m.two(2) -> Ok(3)", "m.two(2) -> Ok(5)", "m.n = 5", "m.note = \"a\\n\""][..], &["k = 5"; 8]]
                .concat()),
        ),
    ]
    .into_iter()
    .map(|(name, digest)| (name.to_string(), digest))
    .collect();
    assert_eq!(digests(&program(), config()), expected);
}

#[test]
fn a_digest_is_kept_only_when_asked_for_and_does_not_depend_on_threads() {
    let p = program();
    for runs in [0, 2] {
        let quiet = Config { digests: false, runs, ..config() };
        assert!(digests(&p, quiet).values().all(Option::is_none), "{runs} runs");
    }
    let many = |jobs| digests(&p, Config { jobs, ..Config { digests: true, ..Config::default() } });
    assert_eq!(many(1), many(8));
}

#[test]
fn a_check_that_did_not_pass_leaves_nothing_to_the_next() {
    let p = program();
    let alone = digests(&p, config());
    let stopped = ["m.refused", "m.blocked", "m.wrong", "m.shrunk"].map(|d| p.prog.find_decl(d).unwrap());
    let mut runner = Runner::new(&p, config());
    for d in plan(&p.prog).into_iter().filter(|d| !stopped.contains(d)) {
        for s in stopped {
            assert!(runner.run(s).iter().all(|c| c.check.status != Status::Pass && c.check.digest.is_none()));
        }
        for c in runner.run(d) {
            assert_eq!(Some(&c.check.digest), alone.get(&format!("{} {}", c.check.decl, c.check.label)));
        }
    }
}
