//! What a seed draws is a promise: every counterexample in a report, a document or an issue names a seed, and every side
//! draws the same values (`crates/lir/README.md`, Generation). Three programs of `src/corpus` have checks that between
//! them take every way a value is drawn, and what each of their runs and traces saw as digests that another program worked
//! out. The judge holds the printed runners to the engine's; `lir/tests/digest.rs` the evaluator.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_ir::load_sources;
use spec_lang_testing::{Config, run_all};
use spec_lang_types::Checked;

macro_rules! drawn {
    ($program:literal) => {
        (
            include_str!(concat!("../../../corpus/", $program, "/draws.slg")),
            include_str!(concat!("../../../corpus/", $program, "/digests.tsv")),
        )
    };
}

fn agree((program, digests): (&str, &str), jobs: usize) {
    let loaded = load_sources(vec![("draws".into(), "draws.slg".into(), program.into())]);
    let program = Checked::typed(loaded.unwrap_or_else(|f| panic!("{}", f.render()))).unwrap();
    let cfg = Config { jobs, digests: true, ..Config::default() };
    let seen = run_all(&program, cfg).checks;
    let lines = seen.iter().map(|c| format!("{}\t{}\n", c.decl, c.digest.map_or("none".into(), |d| d.to_string())));
    assert_eq!(lines.collect::<String>(), digests, "{jobs} threads");
}

#[test]
fn every_run_and_trace_sees_what_another_program_says() {
    for jobs in [1, 4] {
        agree(drawn!("draws-of-a-seed"), jobs);
    }
}

#[test]
fn so_do_those_of_lengths_of_time() {
    agree(drawn!("draws-of-time"), 4);
}

#[test]
fn so_do_those_of_every_other_number() {
    agree(drawn!("draws-of-numbers"), 4);
}
