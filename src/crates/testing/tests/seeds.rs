//! What a seed draws is a promise: every counterexample in a report, a document or an issue names a seed, and every
//! printed runner draws the same values (`crates/lir/README.md`, Tests as data). The committed list holds the draws of
//! ten checks under three seeds; `BLESS=1` rewrites it, which says that every old seed now means something else.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_ir::load_sources;
use spec_lang_testing::{Config, run_all};
use spec_lang_types::Checked;

const PROGRAM: &str = include_str!("seeds/draws.slg");
const DRAWS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/seeds/draws.txt");

fn program() -> Checked {
    match load_sources(vec![("m".into(), "m.slg".into(), PROGRAM.to_string())]) {
        Ok(p) => Checked::typed(p).unwrap(),
        Err(f) => panic!("{}", f.render()),
    }
}

/// `seed check drawn`, one line per check and seed.
fn draws(jobs: usize) -> String {
    let p = program();
    let mut out = String::new();
    for seed in [0, 1, 7] {
        let cfg = Config {
            seed,
            runs: 4,
            traces: 8,
            steps: 4,
            prefix: 4,
            reached_only: false,
            verdict_only: false,
            jobs,
            digests: false,
        };
        for c in run_all(&p, cfg).checks {
            let d = c.diag.unwrap_or_else(|| panic!("{} drew nothing", c.decl));
            assert_eq!(d.code, "E-CLAIM", "{}: {d:?}", c.decl);
            let found = d.found.unwrap_or_else(|| panic!("{} shows no draw", c.decl));
            out.push_str(&format!("{seed} {} {found}\n", c.decl));
        }
    }
    out
}

#[test]
fn a_seed_draws_what_it_always_drew() {
    let now = draws(1);
    if std::env::var_os("BLESS").is_some() {
        std::fs::write(DRAWS, &now).unwrap();
    }
    let want = std::fs::read_to_string(DRAWS).unwrap();
    for (now, want) in now.lines().zip(want.lines()) {
        assert_eq!(now, want);
    }
    assert_eq!(now.lines().count(), want.lines().count());
    assert_eq!(draws(4), now, "the draws depend on the number of threads");
}
