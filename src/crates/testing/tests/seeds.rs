//! What a seed draws is a promise: every counterexample in a report, a document or an issue names a seed, and every side
//! draws the same values (`crates/lir/README.md`, Generation). Several programs of `src/corpus` have checks that between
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

#[test]
fn so_do_those_of_dates() {
    agree(drawn!("draws-of-dates"), 4);
}

#[test]
fn so_do_those_of_addresses() {
    agree(drawn!("draws-of-urls"), 4);
}

#[test]
fn so_do_those_of_patterns() {
    agree(drawn!("draws-of-patterns"), 4);
}

#[test]
fn so_do_those_of_bytes() {
    agree(drawn!("draws-of-bytes"), 4);
}

#[test]
fn so_do_those_of_tokens() {
    agree(drawn!("draws-of-tokens"), 4);
}

#[test]
fn so_do_those_of_ids() {
    agree(drawn!("draws-of-ids"), 4);
}

#[test]
fn so_do_those_of_close_traces() {
    agree(drawn!("draws-of-close-traces"), 1);
    agree(drawn!("draws-of-close-traces"), 4);
}

#[test]
fn so_do_those_that_start_from_a_given() {
    agree(drawn!("draws-from-a-given"), 1);
    agree(drawn!("draws-from-a-given"), 4);
}

#[test]
fn so_do_those_under_labels() {
    agree(drawn!("draws-of-labels"), 4);
}

/// A law over values draws what a test of its name with its parameters draws. Without a state both see those alone.
#[test]
fn a_law_over_values_sees_what_a_property_sees() {
    let of = |same: &str| {
        let text = format!("type Pair(a: Int, of: List[Text]);\n{same}");
        let program = Checked::typed(load_sources(vec![("m".into(), "m.slg".into(), text)]).unwrap()).unwrap();
        run_all(&program, Config { digests: true, ..Config::default() }).checks.pop().unwrap().digest.unwrap()
    };
    let law = of("law same(n: 1..=900, p: Pair, m: Map[Text, Pair]) = n != 0 or p == p;");
    assert_eq!(law, of("test same(n: 1..=900, p: Pair, m: Map[Text, Pair]) = { assert n != 0 or p == p; }"));
    assert_ne!(law, of("law other(n: 1..=900, p: Pair, m: Map[Text, Pair]) = n != 0 or p == p;"));
}
