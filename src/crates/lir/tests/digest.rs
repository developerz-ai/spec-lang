//! The LIR's evaluator gives the digest the engine gives, on a check of every kind. What the digests are made of is
//! written out in `testing/tests/digest.rs`; `src/bin/corpus` compares them on every program.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_ir::load_sources;
use spec_lang_lir::eval;
use spec_lang_testing::{Config, run_all};
use spec_lang_types::Checked;

const PROGRAM: &str = include_str!("../../testing/tests/digest.slg");
/// The text of a program of `corpus/`, and its digests.
macro_rules! drawn {
    ($program:literal) => {
        (
            include_str!(concat!("../../../corpus/", $program, "/draws.slg")),
            include_str!(concat!("../../../corpus/", $program, "/digests.tsv")),
        )
    };
}

#[test]
fn both_evaluators_saw_the_same() {
    let program = Checked::typed(load_sources(vec![("m".into(), "m.slg".into(), PROGRAM.into())]).unwrap()).unwrap();
    let lir = spec_lang_lir::lower(&program).unwrap();
    for (digests, jobs) in [(true, 1), (true, 8), (false, 8)] {
        let cfg = Config { digests, jobs, ..Config::default() };
        let engine: Vec<_> = run_all(&program, cfg).checks.iter().map(|c| c.digest).collect();
        let lir: Vec<_> = eval::run_all(&lir, cfg).iter().map(|c| c.digest).collect();
        assert_eq!(engine, lir);
        assert_eq!(engine.iter().flatten().count(), if digests { 11 } else { 0 });
    }
}

/// The digests of `corpus/draws-of-*` come from programs that share no code with either evaluator.
fn agree((program, digests): (&str, &str)) {
    let sources = vec![("draws".into(), "draws.slg".into(), program.into())];
    let program = Checked::typed(load_sources(sources).unwrap()).unwrap();
    let lir = spec_lang_lir::lower(&program).unwrap();
    let seen = eval::run_all(&lir, Config { digests: true, ..Config::default() });
    let lines = lir.checks.iter().zip(&seen);
    let lines = lines.map(|(c, r)| format!("{}\t{}\n", c.decl, r.digest.map_or("none".into(), |d| d.to_string())));
    assert_eq!(lines.collect::<String>(), digests);
}

#[test]
fn a_seed_draws_what_another_program_says() {
    agree(drawn!("draws-of-a-seed"));
}

#[test]
fn so_do_lengths_of_time() {
    agree(drawn!("draws-of-time"));
    agree(drawn!("draws-of-tokens"));
}

#[test]
fn so_does_every_other_number() {
    agree(drawn!("draws-of-numbers"));
}
