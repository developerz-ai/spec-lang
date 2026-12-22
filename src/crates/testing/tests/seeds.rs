//! What a seed draws is a promise: every counterexample in a report, a document or an issue names a seed, and every side
//! draws the same values (`crates/lir/README.md`, Generation). `src/corpus/draws-of-a-seed/` holds a program whose
//! checks between them take every way a value is drawn, and what each of its 1,700 runs and traces saw as digests that
//! another program worked out. The judge holds the printed runners to the engine's; `lir/tests/digest.rs` the evaluator.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_ir::load_sources;
use spec_lang_testing::{Config, run_all};
use spec_lang_types::Checked;

const PROGRAM: &str = include_str!("../../../corpus/draws-of-a-seed/draws.slg");
const DIGESTS: &str = include_str!("../../../corpus/draws-of-a-seed/digests.tsv");

#[test]
fn every_run_and_trace_sees_what_another_program_says() {
    let loaded = load_sources(vec![("draws".into(), "draws.slg".into(), PROGRAM.into())]);
    let program = Checked::typed(loaded.unwrap_or_else(|f| panic!("{}", f.render()))).unwrap();
    for jobs in [1, 4] {
        let cfg = Config { jobs, digests: true, ..Config::default() };
        let seen = run_all(&program, cfg).checks;
        let lines = seen.iter().map(|c| format!("{}\t{}\n", c.decl, c.digest.map_or("none".into(), |d| d.to_string())));
        assert_eq!(lines.collect::<String>(), DIGESTS, "{jobs} threads");
    }
}
