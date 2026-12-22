//! Where a law's traces start: a random start the law's own parameters
//! refute was never allowed and judges no rule; a start the rules reached
//! judges them, whatever step the law breaks at.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_diag::contract::Reached;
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
    let Evidence::Traces(traces) = law.evidence else { panic!("{:?}", law.evidence) };
    assert!(traces.lawful > 0 && traces.lawful < 100, "{} of 100 random starts were judged", traces.lawful);
    assert_eq!((traces.judged, traces.steps), (100 + traces.lawful, 6));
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
    let shown = law.diag.unwrap().counterexample.unwrap();
    assert_eq!((shown.broke_at, shown.start.reached), (0, Reached::By(vec!["m.spoil();".to_string()])));
}

/// What a law cannot be evaluated on is its own fault, and the smallest such world is shown.
#[test]
fn a_law_without_an_answer_on_a_drawn_world_is_red_with_that_world() {
    let law = law("type Key = 1..=4;
        state rows: Map[Key, Int];
        pub rule touch(k: Key) = { rows[k] = rows[k] + 1; }
        law keyed(t: Trace[touch]) = t.states.all(w => w.rows.keys.all(k => w.rows[k + 10] == 0));");
    let said = law.diag.unwrap();
    assert_eq!((law.status, said.code), (Status::Fail, "F-LAW"));
    assert_eq!(said.message, "the law failed with Missing instead of giving a Bool");
    let shown = said.counterexample.unwrap();
    assert_eq!((shown.broke_at, shown.start.reached), (0, Reached::NotSearched));
    let (_, rows) = &shown.start.world[0];
    assert!(rows.starts_with("Map(") && rows.ends_with(" -> 0)") && !rows.contains(','), "{rows}");
}

/// It has no answer for one `k` in a hundred. The world is drawn with one that breaks it, and judged with that one.
#[test]
fn the_parameters_that_leave_a_law_without_an_answer_are_kept_with_the_world() {
    let law = law("state n: 0..=1 = 0;
        pub rule rest() = { }
        law keyed(t: Trace[rest], k: 1..=100) = t.states.all(w => w.n == 0 or k != 50 or [1][k] == 1);");
    assert_eq!(law.status, Status::Fail);
    assert_eq!(law.diag.unwrap().counterexample.unwrap().with, [("k".to_string(), "50".to_string())]);
}

const TRUSTING: &str = "
type Row(no: 1..=99, name: Text = \"\");
state rows: Map[1..=99, Row];
pub rule put(no: 1..=99) = { rows[no] = Row(no); }
@guard(no in rows else NoRow)
pub rule drop(no: 1..=99) = { rows.remove(rows[no].no); }
law keyed(t: Trace[drop]) = t.steps.all(s => s.reply.is(Ok(_)) implies not (s.event.no in s.after.rows));
";

/// The law that is offered traces every rule that writes what it reads: with it in the program the check is green.
#[test]
fn the_missing_law_that_is_offered_is_enough() {
    let red = law(TRUSTING);
    assert_eq!(red.status, Status::Fail);
    let offered = red.diag.unwrap().alternatives.into_iter().find_map(|a| a.edits.into_iter().next()).unwrap();
    assert!(offered.text.contains("Trace[drop | put]"), "{}", offered.text);
    let green = law(&format!("{TRUSTING}{}", offered.text));
    assert_eq!(green.status, Status::Pass, "{:?}", green.diag);
    // The same law over fewer rules says nothing of where a trace starts.
    let fewer = law(&format!("{TRUSTING}{}", offered.text.replace("drop | put", "drop")));
    assert_eq!(fewer.status, Status::Fail);
}

/// Where no drawn world is left the evidence says so, and by which laws; where one is, it counts. No drawn list has more
/// than 40 items.
#[test]
fn a_law_that_was_never_judged_from_a_drawn_world_says_which_laws_left_none() {
    let program = |least: &str| {
        format!(
            "state n: List[Int] = [];
            state m: 0..=9 = 0;
            pub rule up() = {{ n = n + [0]; }}
            pub rule on(k: 0..=9) = {{ m = k; }}
            law is_long(t: Trace[up]) = t.states.all(it.n.size >= {least});
            law always(t: Trace[on]) = t.states.all(it.m >= 0);
            law keyed(t: Trace[up]) = t.steps.all(it.after.n.size == it.before.n.size + 1);"
        )
    };
    let evidence = |or| law(&program(or)).evidence;
    let Evidence::Traces(closed) = evidence("50") else { panic!() };
    assert_eq!((closed.lawful, closed.closed_by()), (0, vec!["m.is_long"]));
    assert_eq!(
        evidence("50").to_string(),
        "sampled(200 traces of up to 6 steps, judged only from reached worlds: no drawn one satisfies `is_long`)"
    );
    let Evidence::Traces(open) = evidence("0") else { panic!() };
    assert_eq!((open.lawful, open.closed_by()), (100, vec![]));
}
