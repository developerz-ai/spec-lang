//! What a law and a test see of events: a delivery late, twice and overtaken, and the same story for the same seed.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_diag::contract::Counterexample as Shown;
use spec_lang_ir::load_sources;
use spec_lang_testing::{BrokenTrace, Choice, Config, Counterexample, Judged, Next, Runner, Status, run_all};
use spec_lang_types::Checked;

fn program(src: &str) -> Checked {
    let loaded = load_sources(vec![("m".into(), "m.slg".into(), src.into())]);
    Checked::typed(loaded.unwrap_or_else(|f| panic!("{}", f.render()))).unwrap()
}

/// A shop that ships an order once it is paid. An order is paid once.
const SHOP: &str = "
event paid(order: Int);
type Order = 1..=9;
state asked: List[Int];
state shipped: List[Int];
@guard(not (order in asked) else Again)
rule pay(order: Order) = { asked.push(order); paid.emit(order); }
rule aside() = { }
@on(paid) rule ship(order: Int) = { shipped.push(order); }
";

/// The law `l` over `trace` in the shop, from worlds its rules reach.
fn law(trace: &str, body: &str, jobs: usize) -> Judged {
    judged(SHOP, trace, body, jobs)
}

fn judged(shop: &str, trace: &str, body: &str, jobs: usize) -> Judged {
    let p = program(&format!("{shop} law l(t: Trace[{trace}]) = {body};"));
    let cfg = Config { steps: 12, jobs, reached_only: true, ..Config::default() };
    let decl = p.prog.find_decl("m.l").unwrap();
    Runner::new(&p, cfg).run(decl).pop().unwrap()
}

fn holds(trace: &str, body: &str) {
    let j = law(trace, body, 4);
    assert_eq!(j.check.status, Status::Pass, "{body}: {:?}", j.check.diag);
}

/// The run that breaks a law as calls, with an `assert` where that says what the law asks.
fn written(c: Shown) -> String {
    c.test.or(c.calls).unwrap()
}

/// The smallest trace that breaks it, and how it is shown.
fn breaks(trace: &str, body: &str) -> (BrokenTrace, String) {
    let j = law(trace, body, 4);
    assert_eq!(j.check.status, Status::Fail, "{body}");
    let Counterexample::Trace(t) = j.found.unwrap().case else { panic!("a law gives a trace") };
    (t, written(j.check.diag.unwrap().counterexample.unwrap()))
}

/// `C` a call, `0` the first that waits, `again` the last once more.
fn shape(t: &BrokenTrace) -> Vec<String> {
    let one = |c: &Choice| match c.next {
        Next::Call(_) => "C".to_string(),
        Next::Ready(n) => n.to_string(),
        Next::Again(n) => format!("again {n}"),
        Next::Due(_) | Next::Advance(_) | Next::Crash => panic!("no time passes here"),
    };
    t.steps.iter().map(one).collect()
}

#[test]
fn a_delivery_may_be_late() {
    let (t, test) = breaks("pay", "t.states.all(w => w.asked.all(it in w.shipped))");
    assert_eq!(shape(&t), ["C"]);
    // A test delivers it before anything else.
    assert!(test.contains("  pay(") && !test.contains("  assert "), "{test}");
}

#[test]
fn a_delivery_may_come_twice() {
    let (t, test) = breaks("pay", "t.states.all(w => w.shipped.distinct().size == w.shipped.size)");
    assert_eq!(shape(&t), ["C", "0", "again 0"]);
    assert!(test.contains("// then runs m.ship(1);\n  // once more runs m.ship(1);"), "{test}");
}

#[test]
fn a_delivery_may_be_overtaken_by_one_of_another_commit() {
    let (t, _) = breaks("pay", "t.states.all(w => w.shipped.size == 1 implies w.asked[0] in w.shipped)");
    assert_eq!(shape(&t), ["C", "C", "1"]);
}

#[test]
fn a_delivery_is_not_overtaken_by_one_of_its_own_commit() {
    let shop = format!("{SHOP} rule pay_two(order: Order) = {{ paid.emit(order); paid.emit(order + 100); }}");
    let j = judged(&shop, "pay_two", "t.states.all(w => w.shipped.all(it < 100 or it - 100 in w.shipped))", 4);
    assert_eq!(j.check.status, Status::Pass, "{:?}", j.check.diag);
    // The same said of the later one is false, so the law above is not true for want of deliveries.
    let j = judged(&shop, "pay_two", "t.states.all(w => w.shipped.all(it > 100 or it + 100 in w.shipped))", 4);
    assert_eq!(j.check.status, Status::Fail);
}

#[test]
fn nothing_is_shipped_that_was_not_paid() {
    holds("pay", "t.states.all(w => w.shipped.all(it in w.asked))");
}

/// A law over the rule that emits is one over the listener too: its steps are there, by its name.
#[test]
fn a_delivery_is_a_step_of_the_trace() {
    let (t, _) = breaks("pay", "t.steps.all(s => not s.event.is(ship(_)))");
    assert_eq!(shape(&t), ["C", "0"]);
}

/// A rule that listens is called by its event alone, with what that carries: 200 is no order.
#[test]
fn a_listener_is_not_called_by_itself() {
    holds("pay | ship", "t.states.all(w => w.shipped.all(it < 10))");
    breaks("aside | ship", "t.states.all(w => w.shipped.all(it < 10))");
}

/// The calls before the start may pay; what that causes is done where the trace starts.
#[test]
fn nothing_is_under_way_where_a_trace_starts() {
    holds("aside", "t.steps.all(s => s.event.is(aside()))");
}

#[test]
fn one_seed_is_one_story_on_any_number_of_threads() {
    let of = |jobs| {
        let j = law("pay", "t.states.all(w => w.shipped.size == 1 implies w.asked[0] in w.shipped)", jobs);
        format!("{:?} {:?}", j.check.diag, j.check.evidence)
    };
    assert_eq!(of(1), of(4));
    assert_eq!(of(1), of(16));
}

/// Two calls of one rule, so the test's body says nothing of the order: a run of it takes one, and a seed keeps it.
#[test]
fn a_test_that_leans_on_an_order_the_language_does_not_give_fails_for_some_seed() {
    let p = program(
        "event paid(order: Int);
        state shipped: List[Text];
        rule pay_all() = { paid.emit(1); }
        @on(paid) rule ship(order: Int) = { shipped.push(\"ship\"); }
        @on(paid) rule bill(order: Int) = { shipped.push(\"bill\"); }
        test leans = { pay_all(); shipped -> [\"ship\", \"bill\"]; }
        test does_not = { pay_all(); shipped.sort() -> [\"bill\", \"ship\"]; }",
    );
    let of = |seed| {
        let report = run_all(&p, Config { seed, ..Config::default() });
        report.checks.iter().map(|c| c.status).collect::<Vec<_>>()
    };
    let runs: Vec<_> = (0..20).map(of).collect();
    assert!(runs.iter().all(|r| r[1] == Status::Pass));
    assert!(runs.iter().any(|r| r[0] == Status::Pass) && runs.iter().any(|r| r[0] == Status::Fail));
    assert_eq!(runs, (0..20).map(of).collect::<Vec<_>>());
}

#[test]
fn a_test_that_fails_says_which_delivery_was_refused() {
    let p = program(
        "event paid(order: Int);
        state shipped: Set[Int];
        rule pay(order: Int) = { paid.emit(order); }
        @on(paid) @guard(order < 9 else Heavy) rule ship(order: Int) = { shipped.insert(order); }
        test ships = { pay(9); assert 9 in shipped; }",
    );
    let report = run_all(&p, Config::default());
    let notes = report.checks[0].diag.clone().unwrap().notes.join("\n");
    assert!(notes.contains("refused in this run, after a step: m.ship(9) -> fail Heavy"), "{notes}");
}

#[test]
fn events_that_cause_each_other_end_a_test_with_an_error() {
    let p = program(
        "event ping(); event pong();
        state n: Int = 0;
        rule start() = { ping.emit(); }
        @on(ping) rule to() = { n = n + 1; pong.emit(); }
        @on(pong) rule fro() = { ping.emit(); }
        test ends = { start(); assert n > 0; }
        law grows(t: Trace[start]) = t.steps.all(s => s.after.n >= s.before.n);",
    );
    let report = run_all(&p, Config { traces: 20, ..Config::default() });
    let diag = report.checks[0].diag.clone().unwrap();
    assert!(diag.code == "E-RUNTIME" && diag.message.contains("`m.fro` and `m.to` start each other"), "{diag:?}");
    // Its traces end, so the law is still judged.
    assert_eq!(report.checks[1].status, Status::Pass, "{:?}", report.checks[1].diag);
}
