//! Numbers a program draws: the same for the same seed, and a counterexample that is pasted draws what the trace drew.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_ir::load_sources;
use spec_lang_testing::{Config, Status, run_all};
use spec_lang_types::Checked;

const DICE: &str = "
state thrown: List[Int];
rule throw() = { thrown.push(random.int(1..=6)); }
law no_pairs(t: Trace[throw]) = t.states.all(w => w.thrown.size != 2 or w.thrown[0] != w.thrown[1]);
";

fn program(src: &str) -> Checked {
    let loaded = load_sources(vec![("m".into(), "m.slg".into(), src.into())]);
    Checked::typed(loaded.unwrap_or_else(|f| panic!("{}", f.render()))).unwrap()
}

fn reached() -> Config {
    Config { reached_only: true, ..Config::default() }
}

#[test]
fn a_pasted_counterexample_draws_what_the_trace_drew() {
    for seed in 0..5 {
        let report = run_all(&program(DICE), Config { seed, ..reached() });
        let law = &report.checks[0];
        assert_eq!(law.status, Status::Fail, "some two throws are a pair");
        let shown = law.diag.clone().unwrap().counterexample.unwrap();
        assert_eq!(shown.test.matches("m.throw()").count(), 2, "{}", shown.test);
        let test = shown.test.replace("m.throw()", "throw()").replace("\n}", "\n  assert thrown[0] == thrown[1];\n}");
        // Under another base seed too: what it draws is written in it.
        let again = run_all(&program(&format!("{DICE}{test}")), Config { seed: seed + 100, ..reached() });
        let pasted = again.checks.iter().find(|c| c.name.ends_with("_counterexample")).unwrap();
        assert_eq!(pasted.status, Status::Pass, "seed {seed}: {test}\n{:?}", pasted.diag);
    }
}

#[test]
fn each_run_of_a_property_draws_its_own_numbers() {
    let p = program(
        "rule roll() -> Int = random.int(1..=6);
        test never_six(n: Int) = { assert roll() < 6; }
        test in_range(n: Int) = { let r = roll(); assert 1 <= r <= 6; }",
    );
    let of = |jobs| {
        let checks = run_all(&p, Config { jobs, ..Config::default() }).checks;
        checks.iter().map(|c| (c.status, format!("{:?}", c.diag))).collect::<Vec<_>>()
    };
    let one = of(1);
    assert_eq!([one[0].0, one[1].0], [Status::Fail, Status::Pass]);
    assert_eq!(one, of(8));
}
