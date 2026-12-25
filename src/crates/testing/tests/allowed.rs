//! What may take only so many steps says whether it was stopped for want of them.

#![allow(clippy::panic, clippy::unwrap_used)]

use spec_lang_ir::load_sources;
use spec_lang_testing::{Allowance, Check, Config, Runner, Status, checks};
use spec_lang_types::Checked;

/// `sum` is paid for in one piece, so a run is stopped with steps left. `wrong` is false on its first run and has no end
/// on some later ones, which other threads may have begun by then.
const PROGRAM: &str = "fn sum(n: Int) -> Int = (1..=n).sum();
test at_once = { assert sum(500) > 0; }
law holds(n: 400..=500) = sum(n) > 0;
state k: Int = 0;
rule up(by: 400..=500) = { k = sum(by); }
law traced(t: Trace[up]) = t.states.all(w => sum(500) > w.k - 1);
fn on(n: Int) -> Int = { var x = n; while x > 0 { x = x + 1; } return x; }
law wrong(n: 0..=9) = if n == 3 then on(n) == 0 else n < 0;
";

fn program() -> Checked {
    let loaded = load_sources(vec![("m".into(), "m.slg".into(), PROGRAM.into())]);
    Checked::typed(loaded.unwrap_or_else(|f| panic!("{}", f.render()))).unwrap()
}

/// How the check ends when each run may take so much: its status, whether it says that it was stopped, and whether any was.
fn ended(p: &Checked, name: &str, each: u64, jobs: usize) -> (Status, bool, bool) {
    let config = Config { runs: 20, traces: 20, jobs, verdict_only: true, ..Config::default() };
    let check: Check = checks(&p.prog).into_iter().find(|c| c.name(&p.prog) == format!("m.{name}")).unwrap();
    let mut runner = Runner::allowed(p, config, Allowance { each, ..Allowance::default() });
    let result = runner.check(check).check;
    (result.status, result.ran_out(), runner.ran_out())
}

#[test]
fn a_run_that_is_stopped_with_steps_left_ran_out() {
    let p = program();
    for name in ["at_once", "holds", "traced"] {
        for each in 40..60 {
            assert_eq!(ended(&p, name, each, 1), (Status::Fail, true, true), "{name}, {each} steps");
        }
        assert_eq!(ended(&p, name, 1_000_000, 1), (Status::Pass, false, false), "{name}");
    }
}

#[test]
fn a_check_that_is_false_did_not_run_out() {
    let p = program();
    for jobs in [1, 2, 8] {
        let (status, ran_out, _) = ended(&p, "wrong", 1_000_000, jobs);
        assert_eq!((status, ran_out), (Status::Fail, false), "{jobs} threads");
    }
}
