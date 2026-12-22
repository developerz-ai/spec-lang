//! A few programs of the corpus printed as one batch project: every check ends in C++ as it does in the LIR's
//! evaluator, whole and in shards. It needs `cmake` and `c++`, as every printed project does.

#![allow(clippy::panic, clippy::expect_used)]

mod support;

use spec_lang_lir::Lir;
use spec_lang_lir::eval::{Config, run_all};
use std::path::Path;
use support::{Batch, field};

/// Of `src/corpus/`: defaults, names, order of ends, undone writes, recursive types, and what nothing reads.
const PROGRAMS: [&str; 8] = [
    "defaults-that-end",
    "evaluation-order",
    "names-of-a-runtime",
    "order-of-ends",
    "state-undeclared-writes",
    "types-in-circles",
    "types-try-call",
    "unused-values",
];

fn programs() -> Vec<(String, Lir)> {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let lowered = |name: &str| {
        let program = spec_lang_ir::load_project(&corpus.join(name)).unwrap_or_else(|f| panic!("{}", f.render()));
        let program = spec_lang_check::check(program).unwrap_or_else(|f| panic!("{:?}", f.errors));
        spec_lang_lir::lower(&program).unwrap_or_else(|ds| panic!("{ds:?}"))
    };
    PROGRAMS.iter().map(|name| (name.to_string(), lowered(name))).collect()
}

#[test]
fn every_check_ends_as_the_evaluator_says() {
    let programs = programs();
    let batch = Batch::built("agree", &programs.iter().map(|(name, lir)| (name.clone(), lir)).collect::<Vec<_>>());
    for (name, lir) in &programs {
        let expected: Vec<(String, &str)> =
            run_all(lir, Config::default()).into_iter().map(|c| (c.name, c.status.as_str())).collect();
        let (code, said, complaint) = batch.run(name, &[]);
        let got: Vec<(String, &str)> =
            said.lines().map(|l| (field(l, "check").to_string(), field(l, "status"))).collect();
        assert_eq!(got, expected, "{name}: {said}{complaint}");
        assert_eq!(code, Some(0), "{name}: a failing check is a line, not an exit code");

        let shard = |i: &str| batch.run(name, &["--shard", i]).1;
        let (even, odd) = (shard("0/2"), shard("1/2"));
        let mut halves = [even.lines(), odd.lines()];
        for (k, line) in said.lines().enumerate() {
            assert_eq!(halves[k % 2].next(), Some(line), "{name}");
        }
    }
    let (code, said, _) = batch.run(PROGRAMS[0], &["--shard", "2/2"]);
    assert_eq!((code, said.as_str()), (Some(2), ""));
}
