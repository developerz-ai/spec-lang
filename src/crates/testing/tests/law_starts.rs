//! Where a law's traces start: a random start the law's own parameters
//! refute was never allowed and judges no rule; a start the rules reached
//! judges them, whatever step the law breaks at.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_ir::load_sources;
use spec_lang_testing::{CheckResult, Config, Evidence, Status, run_all};
use spec_lang_types::Checked;

fn law(src: &str) -> CheckResult {
    let loaded = load_sources(vec![("m".into(), "m.slg".into(), src.into())]);
    let program = Checked::typed(loaded.unwrap_or_else(|f| panic!("{}", f.render()))).unwrap();
    let cfg = Config { traces: 200, steps: 6, ..Config::default() };
    run_all(&program, cfg).checks.into_iter().find(|c| c.decl == "m.keyed").unwrap()
}

/// A key `keyed` draws can miss a bad row that the draw of the start world's check missed too.
const KEYED: &str = "
type Key = 1..=4;
type Row(owner: Key, n: Int = 0);
state rows: Map[Key, Row];
pub rule put(k: Key) = { rows[k] = Row(ROW); }
law keyed(t: Trace[put], k: Key) = t.states.all(w => k in w.rows implies w.rows[k].owner == k);
";

#[test]
fn a_start_the_parameters_refute_is_dropped() {
    let law = law(&KEYED.replace("ROW", "k"));
    assert_eq!(law.status, Status::Pass, "{:?}", law.diag);
    // Dropped traces are not counted among the lawful ones.
    let Evidence::Traces { lawful, .. } = law.evidence else { panic!("{:?}", law.evidence) };
    assert!(lawful > 0 && lawful < 100, "{lawful} of 100 random starts were judged");
}

#[test]
fn a_rule_that_breaks_the_law_is_still_found() {
    let law = law(&KEYED.replace("ROW", "1"));
    assert_eq!(law.status, Status::Fail);
}

#[test]
fn a_reached_start_is_never_dropped() {
    // No traced rule changes anything, so the law can break only at a start `spoil` reached.
    let law = law("
        state n: 0..=1 = 0;
        pub rule spoil() = { n = 1; }
        pub rule rest() = { }
        law keyed(t: Trace[rest]) = t.states.all(w => w.n == 0);
    ");
    assert_eq!(law.status, Status::Fail);
    let notes = law.diag.unwrap().notes.join("\n");
    assert!(notes.contains("false already at the start world"), "{notes}");
}
