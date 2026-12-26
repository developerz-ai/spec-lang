//! What goes wrong with a task and nobody listed: one trace for each thing at each call to the outside.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_diag::contract::Counterexample as Shown;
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

/// The run that breaks a law as calls, with an `assert` where that says what the law asks.
fn written(c: Shown) -> String {
    c.test.or(c.calls).unwrap()
}

/// The test that shows what breaks `m.law_`, and what is said of it.
fn broken(text: &str) -> (String, String) {
    let found = law(text, only_planned());
    assert_eq!(found.status, Status::Fail, "{found:?}");
    let diag = found.diag.unwrap();
    (written(diag.counterexample.unwrap()), diag.notes.join("\n"))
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

/// Such a trace ends with the last run. A deadline that is still on the way is no run.
#[test]
fn nobody_waits_for_a_deadline() {
    let flow =
        "type Door = Open | Shut; type Room(door: Door = Open); state rooms: Map[0..=2, Room] = Map(0 -> Room());
        @edge(Open -> Shut, after: 1h) flow DoorLife(at: Room.door);
        law law_(t: Trace[capture]) = t.states.all(w => w.rooms[0].door == Open);";
    let found = law(&format!("{} {flow}", capture("")), only_planned());
    assert!(found.status == Status::Pass && planned(&found) > 0, "{found:?}");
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

/// The second of two calls that can be lost, and no test can say so of that one alone.
#[test]
fn a_later_call_goes_wrong_too() {
    let task = "task twice(n: 0..=5) = { bank.charge(n); bank.charge(n + 10) else give_up(n); }";
    let text = |law: &str| format!("{SHOP} {task} law law_(t: Trace[twice]) = {law};");
    assert_eq!(planned(&law(&text("true"), Config::default())), 4 * (2 * 3 + 1));
    let (test, notes) = broken(&text("t.states.all(it.failed == t.states.first.failed)"));
    assert!(!test.contains("net.drop") && test.contains("// the reply to `bank.charge(1"), "{test}");
    assert!(notes.contains("the reply to call 2 to the outside is lost"), "{notes}");
}

/// An outage loses what can be lost and nothing else.
#[test]
fn what_cannot_be_lost_is_not_lost_in_an_outage() {
    let text = "handler post { @fails(Lost) task send(n: Int); task keep(n: Int); }
        handler PretendPost(all: mut List[Int] = []) = { post.send(n) -> all.push(n); post.keep(n) -> all.push(n); }
        state done: Set[Int]; rule note(n: Int) = { done.insert(n); }
        task deliver(n: Int) = { post.send(n) else (); post.keep(n); note(n); }
        law law_(t: Trace[deliver]) = t.steps.all(it.reply.is(Ok(_)));";
    let found = law(text, only_planned());
    assert_eq!((found.status, planned(&found)), (Status::Pass, 4 * 4), "{:?}", found.diag);
}

/// A law about the run asks with what the run was given: so many numbers are not drawn alike by chance.
#[test]
fn the_law_is_asked_with_the_arguments_of_the_call() {
    let names = (0..30).map(|i| format!("a{i}")).collect::<Vec<_>>();
    let params = names.iter().map(|name| format!("{name}: Int")).collect::<Vec<_>>().join(", ");
    let args = names.join(", ");
    let text = format!(
        "{SHOP} state noted: Int = 0; rule note() = {{ noted = noted + 1; }}
        @retry(2) task capture({params}) = {{ bank.charge(a0); note(); }}
        law law_(t: Trace[capture], {params}) =
          t.steps.any(it.event.is(capture({args}))) implies t.states.last.noted > t.states.first.noted;"
    );
    let (test, _) = broken(&text);
    assert!(test.contains("net.drop(2);"), "{test}");
}

/// What breaks the law without a fault is shown without one.
#[test]
fn a_fault_that_is_not_needed_is_not_shown() {
    let task = capture("@retry(5)");
    let (test, notes) = broken(&format!("{task} law law_(t: Trace[capture]) = t.states.all(it.charged.size == 0);"));
    assert!(!test.contains("lost") && !test.contains("net.drop"), "{test}");
    assert!(notes.contains("trace 0 of 16 with a fault"), "{notes}");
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

/// The call that is lost is shown as its operation declares it.
#[test]
fn what_went_out_with_a_label_is_not_said() {
    let text = |label: &str| {
        format!(
            "handler post {{ @fails(Lost) task send({label} key: Text, n: Int); }}
            handler PretendPost({label} sent: mut List[Text] = []) = {{ post.send(key, n) -> sent.push(key); }}
            state done: Set[Int]; rule note(n: Int) = {{ done.insert(n); }}
            task deliver({label} key: Text, n: Int) = {{ post.send(key, n: n); note(n); }}
            law law_(t: Trace[deliver], n: Int) =
                t.steps.any(it.event.is(deliver(_, n))) implies t.eventually(n in it.done);"
        )
    };
    let (test, _) = broken(&text("@secret"));
    assert!(test.contains("`post.send(?secret, "), "{test}");
    let (test, _) = broken(&text(""));
    assert!(test.contains("`post.send(\""), "{test}");
}
