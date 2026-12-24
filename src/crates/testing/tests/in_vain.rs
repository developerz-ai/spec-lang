//! A rule whose calls were all refused has shown the law nothing, so there are more traces, up to four times as many. A
//! law that is false of one of them is false.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_ir::load_sources;
use spec_lang_testing::{CheckResult, Config, Evidence, Status, run_all};
use spec_lang_types::Checked;

/// Eight pairs of 3,600 open it.
const DOOR: &str = "
state entered: Int = 0;
@guard(a * 7 == b * 5 + 3 else Wrong)
rule enter(a: 1..=60, b: 1..=60) = { entered = entered + 1; }
law held(t: Trace[enter]) = t.steps.all(CLAIM);
";

fn held(claim: &str, seed: u64, jobs: usize) -> CheckResult {
    let text = DOOR.replace("CLAIM", claim);
    let loaded = load_sources(vec![("m".into(), "m.slg".into(), text)]);
    let program = Checked::typed(loaded.unwrap_or_else(|f| panic!("{}", f.render()))).unwrap();
    let cfg = Config { traces: 20, steps: 6, seed, jobs, digests: true, ..Config::default() };
    run_all(&program, cfg).checks.pop().unwrap()
}

#[test]
fn a_rule_that_was_called_in_vain_is_called_on() {
    let mut late = 0;
    for seed in 0..24 {
        let law = held("it.after.entered >= it.before.entered", seed, 2);
        let Evidence::Traces(traces) = &law.evidence else { panic!("{:?}", law.evidence) };
        assert!(law.status == Status::Pass && law.digest.is_some(), "{seed}: {law:?}");
        match (traces.judged, traces.calls[0].accepted) {
            (20, 1..) => {}
            // It gave up.
            (100, 0) => assert!(law.vacuous, "{seed}"),
            (40 | 60 | 80 | 100, 1..) => {
                late += 1;
                assert!(!law.vacuous, "{seed}");
                // What it finds there is found, whatever the number of threads.
                let [one, four] = [1, 4].map(|jobs| held("it.reply.is(Err(_))", seed, jobs));
                assert!(one.status == Status::Fail, "{seed}: {one:?}");
                assert_eq!(one.diag, four.diag);
            }
            other => panic!("{seed}: {other:?}"),
        }
    }
    assert!(late > 0, "every seed let it through at once or never");
}
