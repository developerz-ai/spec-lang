//! What goes wrong with a task and nobody listed: one trace for each thing at each call to the outside.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_ir::load_sources;
use spec_lang_testing::report::Evidence;
use spec_lang_testing::{CheckResult, Config, Status, run_all};
use spec_lang_types::Checked;

/// Without a drawn trace: what is found is found by a planned one.
fn only_planned() -> Config {
    Config { traces: 0, ..Config::default() }
}

fn all(text: &str, config: Config) -> Vec<CheckResult> {
    let p = load_sources(vec![("m".into(), "m.slg".into(), text.into())]).unwrap_or_else(|e| panic!("{}", e.render()));
    run_all(&Checked::typed(p).unwrap(), config).checks
}

fn law(text: &str, config: Config) -> CheckResult {
    all(text, config).into_iter().find(|c| c.name == "m.law_").unwrap()
}

/// The test that shows what breaks `m.law_`, and what is said of it.
fn broken(text: &str) -> (String, String) {
    let found = law(text, only_planned());
    assert_eq!(found.status, Status::Fail, "{found:?}");
    let diag = found.diag.unwrap();
    (diag.counterexample.unwrap().test, diag.notes.join("\n"))
}

fn planned(c: &CheckResult) -> u32 {
    if let Evidence::Traces(t) = &c.evidence { t.faults } else { 0 }
}

/// A bank that counts how often it was asked.
const SHOP: &str = "
handler bank { @fails(Unreachable) task charge(n: Int); fn times(n: Int) -> Int; }
handler PretendBank(asked: mut List[Int] = []) = {
  bank.charge(n) -> asked.push(n);
  bank.times(n) -> asked.filter(it == n).size;
}
state charged: Map[Int, Int]; state failed: Set[Int];
rule record(n: Int) = { charged[n] = bank.times(n); }
rule give_up(n: Int) = { failed.insert(n); }
";

fn capture(notes: &str) -> String {
    format!("{SHOP} {notes} task capture(n: 0..=5) = {{ bank.charge(n); record(n); }}")
}

const SETTLES: &str = "law law_(t: Trace[capture], n: 0..=5) =
    t.steps.any(it.event.is(capture(n))) implies t.eventually(n in it.charged or n in it.failed);";

/// Five lost replies in a row, and no test says so.
#[test]
fn a_clause_that_nobody_wrote_for_the_last_try_is_found() {
    let with = |exhausted: &str| format!("{} {SETTLES}", capture(&format!("@retry(5, backoff: 2s{exhausted})")));
    let good = law(&with(", exhausted: give_up"), Config::default());
    assert_eq!(good.status, Status::Pass, "{:?}", good.diag);
    let (test, notes) = broken(&with(""));
    assert!(test.contains("\n  net.drop(5);\n"), "{test}");
    assert_eq!(test.matches("// the reply to `bank.charge(").count(), 5, "{test}");
    assert!(notes.contains("the replies are lost, from call 1 to the outside on"), "{notes}");
}

/// A call that nobody heard of is made again: the bank was asked twice.
#[test]
fn one_lost_reply_or_one_stop_is_enough_where_a_second_call_shows() {
    let once = |set: &str| {
        format!(
            "law law_(t: Trace[{set}]) =
            t.states.all(w => w.charged.keys.all(n => w.charged[n] <= 1 or n in t.states.first.charged));"
        )
    };
    let (test, notes) = broken(&format!("{} {}", capture("@retry(5)"), once("capture")));
    assert!(test.contains("\n  net.drop(1);\n"), "{test}");
    assert!(notes.contains("the reply to call 1 to the outside is lost"), "{notes}");
    // Now none can be lost, and one key is one run.
    let safe = capture("@idempotent(n)").replace("@fails(Unreachable) ", "");
    assert_eq!(law(&format!("{safe} {}", once("capture")), Config::default()).status, Status::Pass);
    let (test, notes) = broken(&format!("{safe} {}", once("capture | crash")));
    assert!(test.contains("// the process stops in `bank.charge("), "{test}");
    assert!(notes.contains("the process stops in call 1 to the outside"), "{notes}");
}

#[test]
fn what_starts_a_run_comes_twice() {
    let text = "event ordered(n: Int);
        handler post { @fails(Lost) task send(n: Int); }
        handler PretendPost(sent: mut List[Int] = []) = { post.send(n) -> sent.push(n); }
        state done: List[Int]; rule note(n: Int) = { done.push(n); } rule order(n: Int) = { ordered.emit(n); }";
    let task = "task deliver(n: Int) = { post.send(n) else (); note(n); }";
    let law_ =
        |set: &str| format!("law law_(t: Trace[{set}]) = t.states.all(it.done.size <= t.states.first.done.size + 1);");
    for (on, set) in [("", "deliver"), ("@on(ordered)", "order")] {
        let (_, notes) = broken(&format!("{text} {on} {task} {}", law_(set)));
        assert!(notes.contains("what starts the run comes twice"), "{notes}");
        let once = law(&format!("{text} {on} @idempotent(n) {task} {}", law_(set)), only_planned());
        assert_eq!(once.status, Status::Pass, "{:?}", once.diag);
    }
}

/// Of each call to the outside a lost reply, a lost request and every reply from there on; what starts the run once more;
/// and with `crash` a stop in the call. None where no task calls out, and no call that cannot be lost is lost.
#[test]
fn a_law_says_how_many_it_was_asked_of() {
    let n = |text: &str| planned(&law(text, Config::default()));
    let task = capture("@retry(2, exhausted: give_up)");
    assert_eq!(n(&format!("{task} law law_(t: Trace[capture]) = true;")), 4 * 4);
    assert_eq!(n(&format!("{task} law law_(t: Trace[capture | crash]) = true;")), 4 * 5);
    assert_eq!(n(&format!("{task} law law_(t: Trace[record]) = true;")), 0);
    let safe = task.replace("@fails(Unreachable) ", "");
    assert_eq!(n(&format!("{safe} law law_(t: Trace[capture]) = true;")), 4);
}

#[test]
fn the_verdict_does_not_hang_on_the_number_of_threads() {
    let text = format!("{} {SETTLES}", capture("@retry(5, backoff: 2s)"));
    let of = |jobs| {
        let found = law(&text, Config { jobs, digests: true, ..only_planned() });
        (found.status, found.digest, format!("{:?}", found.diag))
    };
    assert_eq!(of(1), of(8));
}
