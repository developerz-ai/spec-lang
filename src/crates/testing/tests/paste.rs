//! The test a counterexample brings is one: pasted under the law it is read, it runs, and it is red at its `assert`
//! until the law holds of that run.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_ir::load_sources;
use spec_lang_testing::{CheckResult, Config, Kind, Status, run_all};
use spec_lang_types::Checked;

const STOCK: &str = "pub type Fruit = Apple | Pear;

state held: Int = 0;

pub rule hold(n: Int) = { held = held + n; }
rule lose() = { held = 0; }
";

/// Kinds and notes for `m`, and a law of each.
const WORDS: &str = "use vocab;

@allows(module)
kind meter {
  pub state this: Int = 0;
  pub rule up(by: 1..=9) = { this = this + by; }
  law low(t: Trace[this.up]) = t.states.all(w => w.this < 5);
}

@allows(state)
note counted(most: Int) {
  pub rule more() = { this = this + 1; }
  law still(t: Trace[this.more]) = t.steps.all(s => s.after.this <= s.before.this + most);
}
";

/// Every check of a module `m` that may use the modules `shop.stock` and `words`, in source order.
fn checks(text: &str) -> Vec<CheckResult> {
    let files = [("shop.stock", STOCK), ("words", WORDS), ("m", text)]
        .map(|(m, text)| (m.into(), format!("{m}.slg"), text.into()));
    let p = load_sources(files.to_vec()).unwrap_or_else(|f| panic!("{}\n{text}", f.render()));
    run_all(&Checked::typed(p).unwrap(), Config { jobs: 1, ..Config::default() }).checks
}

/// The test that the red law of `text` brings, and how that one ends when it is pasted.
fn pasted(text: &str) -> (String, CheckResult) {
    let red = checks(text).into_iter().find(|c| c.kind == Kind::Law && c.status == Status::Fail);
    let test = red.expect("a red law").diag.unwrap().counterexample.unwrap().test;
    let all = checks(&format!("{text}\n{test}\n"));
    (test, all.into_iter().find(|c| c.kind != Kind::Law && c.name.ends_with("_counterexample")).unwrap())
}

/// It is red where it asserts what the law says.
fn red(text: &str, holds: &str) {
    let (test, ended) = pasted(text);
    let said = ended.diag.unwrap_or_else(|| panic!("green: {test}"));
    assert!(test.contains(&format!("  assert {holds};\n}}")), "{test}");
    assert_eq!((ended.status, said.code), (Status::Fail, "F-TEST"), "{test}\n{said:?}");
    assert!(said.message.starts_with(&format!("assert {holds}")), "{test}\n{}", said.message);
}

/// It runs, and what it cannot say is a comment.
fn green(text: &str, says: &str) {
    let (test, ended) = pasted(text);
    assert_eq!(ended.status, Status::Pass, "{test}\n{:?}", ended.diag);
    assert!(test.contains(says), "{test}");
}

const COUNT: &str = "state n: Int = 0;
rule up(k: 1..=9) -> Int = { n = n + k; return n; }
rule down() = { n = n - 1; }
";

#[test]
fn what_is_asked_of_each_state() {
    red(&format!("{COUNT}law small(t: Trace[up | down]) = t.states.all(w => w.n < 5);"), "n < 5");
    red(&format!("{COUNT}law small(t: Trace[up | down]) = t.states.all(it.n < 5 and it.n > -9);"), "n < 5 and n > -9");
}

#[test]
fn what_is_asked_of_each_step() {
    let by_one = "law by_one(t: Trace[up | down]) =\n  t.steps.all(s =>\n    s.after.n - s.before.n <= 1\n  );";
    red(&format!("{COUNT}{by_one}"), "n - before_n <= 1");
    // The law is false, so what stands before `implies` holds.
    let ups = "law ups(t: Trace[up | down]) = t.steps.all(s => s.event.is(up(_)) implies s.after.n == s.before.n + 1);";
    red(&format!("{COUNT}{ups}"), "n == before_n + 1");
}

#[test]
fn a_drawn_world_and_a_value_for_every() {
    let world = "state left: Int = 0;
@guard(left > 3 else Low)
rule lower() = { left = left - 9; }
";
    let never = format!("{world}law never_below(t: Trace[lower]) = t.states.all(w => w.left >= 0);");
    let steady = "law steady(t: Trace[lower], k: 3..=4) = t.steps.all(s => s.after.left >= s.before.left or k < 3);";
    let (test, _) = pasted(&never);
    assert!(test.starts_with("@given(\n  left -> "), "{test}");
    red(&never, "left >= 0");
    red(&format!("{world}{steady}"), "left >= before_left or k < 3");
}

#[test]
fn a_parameter_of_the_law_keeps_its_type() {
    let far = "law far(t: Trace[up], x: Float, by: Id[User]) = t.states.all(w => w.n < 0 and x == x and by == by);";
    let text = format!("{COUNT}type User(name: Text);\n{far}");
    let (test, _) = pasted(&text);
    assert!(test.contains("  let x: Float = ") && test.contains("  let by: Id[User] = Id("), "{test}");
    red(&text, "n < 0 and x == x and by == by");
}

#[test]
fn names_of_another_module() {
    let fruit = "use shop.stock;
state got: List[stock.Fruit] = [];
rule take(f: stock.Fruit) = { stock.hold(1); got.push(f); }
law few(t: Trace[take]) = t.states.all(w => w.got.size < 1);
";
    let (test, _) = pasted(fruit);
    assert!(test.contains("  take(stock."), "{test}");
    red(fruit, "got.size < 1");
    let steps = "use shop.stock;\nlaw none(t: Trace[stock.hold]) = t.steps.all(s => s.after.held == s.before.held);";
    red(steps, "stock.held == before_held");
}

#[test]
fn what_a_test_cannot_say_is_a_comment() {
    let no_form =
        "  // here the law is broken, which one line of a test cannot say: add an `assert` of what should be so\n}";
    let reply = "law low(t: Trace[up]) = t.steps.all(s => s.reply.is(Ok(_)) implies s.reply.is(Err(_)));";
    green(&format!("{COUNT}{reply}"), no_form);
    // This module can call `hold` and has no name for the state it writes.
    let unnamed = "use shop.stock.hold;
rule take() = { hold(1); }
law none(t: Trace[take]) = t.states.all(w => w.held == 0);";
    green(unnamed, no_form);
    // Neither has it the names of a template.
    let (test, _) = pasted("use words;\nmeter Hall;\n");
    assert!(test.contains("test Hall_low_counterexample = {"), "{test}");
    green("use words;\nmeter Hall;\n", no_form);
    green("use words;\n@counted(0) state n: Int = 0;\n", no_form);
    // It asks something of the whole trace, or of what comes later.
    green(&format!("{COUNT}law short(t: Trace[up]) = t.steps.size < 2;"), no_form);
    green(&format!("{COUNT}law soon(t: Trace[up]) = t.states.all(w => t.within(6s, z => z.n > 9));"), no_form);
}

#[test]
fn it_starts_from_the_given_of_the_law() {
    let (test, ended) = pasted(
        "state n: Int = 0;
state far: Bool = false;
rule up(by: 1..=3) = { n = n + by; }
test at_five = { up(3); up(2); }
@given(at_five, far -> true)
law short(t: Trace[up]) = t.states.all(w => w.n <= 7);",
    );
    assert!(test.starts_with("@given(\n  at_five,\n  far -> true,\n)\ntest short_counterexample = {"), "{test}");
    assert!(test.contains("assert n <= 7;"), "{test}");
    assert_eq!((ended.status, ended.diag.unwrap().code), (Status::Fail, "F-TEST"));
}

#[test]
fn a_call_before_the_trace_lends_a_place() {
    // Only `turn` leads to a world that breaks the law, and a value is no place to lend.
    let text = "state on: Bool = false;
state looks: Int = 0;
rule turn(at: mut (Int, Bool), sure: ref Bool) -> Int = machine { at = (7, sure); on = true; return 7; }
rule look() = { looks = looks + 1; }
";
    for more in ["", "const at1: Int = 0;\n"] {
        let text = format!("{text}{more}law off(t: Trace[look]) = t.steps.all(s => not s.after.on);");
        let (test, _) = pasted(&text);
        let at = if more.is_empty() { "at1" } else { "at1_" };
        assert!(test.contains(&format!("  var {at}: (Int, Bool) = (")), "{test}");
        assert!(test.contains(&format!("  turn(mut {at}, sure: ref sure1) -> 7;")), "{test}");
        red(&text, "not on");
    }
}
