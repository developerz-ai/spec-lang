//! A few programs of the corpus and those of `tests/programs`, printed as one batch project: every check ends in C++ as
//! it does in the LIR's evaluator, whole and in shards. It needs `cmake` and `c++`, as every printed project does.

#![allow(clippy::panic, clippy::expect_used)]

mod support;

use spec_lang_lir::Lir;
use spec_lang_lir::eval::{CheckOutcome, Config, run_all};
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
    let own = Path::new(env!("CARGO_MANIFEST_DIR"));
    let lowered = |dir: &Path| {
        let program = spec_lang_ir::load_project(dir).unwrap_or_else(|f| panic!("{}", f.render()));
        let program = spec_lang_check::check(program).unwrap_or_else(|f| panic!("{:?}", f.errors));
        spec_lang_lir::lower(&program).unwrap_or_else(|ds| panic!("{ds:?}"))
    };
    let corpus = PROGRAMS.iter().map(|name| (*name, own.join("../../corpus").join(name)));
    let all =
        corpus.chain(["caused", "left-out", "no-start"].map(|name| (name, own.join("tests/programs").join(name))));
    all.map(|(name, dir)| (name.to_string(), lowered(&dir))).collect()
}

#[test]
fn every_check_ends_as_the_evaluator_says() {
    let programs = programs();
    let batch = Batch::built("agree", &programs.iter().map(|(name, lir)| (name.clone(), lir)).collect::<Vec<_>>());
    for (name, lir) in &programs {
        let end = |c: CheckOutcome| (c.name, c.status.as_str(), c.diag.map(|d| d.code.to_string()));
        let expected: Vec<_> = run_all(lir, Config::default()).into_iter().map(end).collect();
        let (code, said, complaint) = batch.run(name, &[]);
        let got = |l| (field(l, "check").to_string(), field(l, "status"), support::said(l, "code").map(str::to_string));
        let got: Vec<_> = said.lines().map(got).collect();
        assert_eq!(got, expected, "{name}: {said}{complaint}");
        let green =
            |(_, status, code): &(_, &str, Option<String>)| *status == "pass" || code.as_deref() == Some("B-FOREIGN");
        assert_eq!(code, Some(i32::from(!expected.iter().all(green))), "{name}: {said}");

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
