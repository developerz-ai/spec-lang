//! The test a counterexample brings is one: pasted under the law it is taken without a word, no error and no warning, and
//! it is red at its `assert` until the law holds of that run. Where calls and an `assert` cannot say it, there is none.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_check::{check, lint};
use spec_lang_diag::contract::Counterexample;
use spec_lang_ir::load_sources;
use spec_lang_testing::{CheckResult, Config, Kind, Status, run_all};

const STOCK: &str = "pub type Fruit = Apple | Pear;
pub type Basket(fruit: Fruit);

state held: Int = 0;

@uses(held.write)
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

/// Every check of a module `m` that may use the modules `shop.stock` and `words`, in source order, and what the check of
/// the program warns of.
fn checks(text: &str) -> (Vec<CheckResult>, Vec<String>) {
    all_checks(text, None)
}

/// The same with a module `desk` that uses `m`.
fn all_checks(text: &str, desk: Option<&str>) -> (Vec<CheckResult>, Vec<String>) {
    let files =
        [("shop.stock", STOCK), ("words", WORDS), ("m", text)].into_iter().chain(desk.map(|text| ("desk", text)));
    let files = files.map(|(m, text)| (m.into(), format!("{m}.slg"), text.into()));
    let p = load_sources(files.collect()).unwrap_or_else(|f| panic!("{}\n{text}", f.render()));
    let p = check(p).unwrap_or_else(|f| panic!("{:?}\n{text}", f.errors));
    let warned = lint(&p.prog, &p.typed).iter().map(|d| format!("{} {}", d.code, d.message)).collect();
    (run_all(&p, Config { jobs: 1, ..Config::default() }).checks, warned)
}

/// What the red law of `text` brings.
fn shown(text: &str) -> Counterexample {
    shown_of(&checks(text).0)
}

fn shown_of(all: &[CheckResult]) -> Counterexample {
    let red = all.iter().find(|c| c.kind == Kind::Law && c.status == Status::Fail);
    red.expect("a red law").diag.clone().unwrap().counterexample.unwrap()
}

/// The test that it brings, and how that one ends when it is pasted. The program says no more with it than without.
fn pasted(text: &str) -> (String, CheckResult) {
    let test = shown(text).test.expect("a test");
    let (all, warned) = checks(&format!("{text}\n{test}\n"));
    assert_eq!(warned, checks(text).1, "{test}");
    (test, all.into_iter().find(|c| c.kind != Kind::Law && c.name.contains("_counterexample")).unwrap())
}

/// It is red where it asserts what the law says.
fn red(text: &str, holds: &str) {
    let (test, ended) = pasted(text);
    let said = ended.diag.unwrap_or_else(|| panic!("green: {test}"));
    assert!(test.contains(&format!("  assert {holds};\n}}")), "{test}");
    assert_eq!((ended.status, said.code), (Status::Fail, "F-TEST"), "{test}\n{said:?}");
    assert!(said.message.starts_with(&format!("assert {holds}")), "{test}\n{}", said.message);
}

/// Nothing is offered as a test: it would be green, and hold nothing.
fn no_test(text: &str) {
    let c = shown(text);
    assert_eq!((c.test, c.yet), (None, false), "{text}");
}

/// Nothing is offered either, and it is said that a test could ask it.
fn no_test_yet(text: &str) {
    let c = shown(text);
    assert_eq!((c.test, c.yet), (None, true), "{text}");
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

/// The test has a name for what was before the step, and nothing shadows: neither a name of the module nor one of the law.
#[test]
fn what_was_before_the_step_has_a_name_that_is_free() {
    let up = "s.after.n <= s.before.n";
    for (law, asks) in [
        (
            format!("law steady(t: Trace[up], before_n: 0..=3) = t.steps.all(s => {up} + before_n - 3);"),
            "+ before_n - 3",
        ),
        (format!("law steady(t: Trace[up]) = t.steps.all(s => {up} and [1].all(before_n => before_n > 0));"), ""),
        (
            format!("const before_n: Int = 0;\nlaw steady(t: Trace[up]) = t.steps.all(s => {up} + before_n);"),
            "+ before_n",
        ),
        (
            format!(
                "const before_n_: Int = 0;\nlaw steady(t: Trace[up], before_n: 0..=3) = t.steps.all(s => {up} + before_n);"
            ),
            "+ before_n",
        ),
    ] {
        let (test, ended) = pasted(&format!("{COUNT}{law}"));
        let name = if law.contains("before_n_") { "before_n__" } else { "before_n_" };
        assert!(
            test.contains(&format!("  let {name} = n;\n")) && test.contains(&format!("n <= {name} {asks}")),
            "{test}"
        );
        assert_eq!((ended.status, ended.diag.unwrap().code), (Status::Fail, "F-TEST"), "{test}");
    }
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
    let far = "law far(t: Trace[up], x: Float, by: Id[User]) = t.states.all(w => w.n < 0 and (x < 1.0 or x > -9.0) and [by].size < 2);";
    let text = format!("{COUNT}type User(name: Text);\n{far}");
    let (test, _) = pasted(&text);
    assert!(test.contains("  let x: Float = ") && test.contains("  let by: Id[User] = Id("), "{test}");
    red(&text, "n < 0 and (x < 1.0 or x > -9.0) and [by].size < 2");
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

/// `up(5) and up(5)`: what stands twice in a law over a trace is a warning there, and an `assert` that has it is refused.
#[test]
fn what_asks_nothing_is_left_out() {
    let law = |claim: &str| format!("{COUNT}law small(t: Trace[up | down], k: 1..=9) = t.states.all(w => {claim});");
    for (claim, asks) in [
        ("w.n < 5 and w.n < 5", "n < 5"),
        ("(w.n < 5 or w.n > 90) and (w.n < 5 or w.n > 90)", "n < 5 or n > 90"),
        ("k > 0 implies w.n < 5", "n < 5"),
        ("1 < 2 implies (w.n < 5 and w.n < 5)", "n < 5"),
        ("k > 0 implies (true implies w.n < k)", "n < k"),
        ("w.n > -90 and (w.n < 5 or w.n < 5)", "n > -90 and (n < 5)"),
        // One side of one is said twice again.
        ("w.n < 5 or (w.n < 5 or w.n < 5)", "n < 5"),
        ("(w.n < 5 and w.n < 5 or w.n > 90) and (w.n < 5 or w.n > 90)", "(n < 5) or n > 90"),
        ("w.n < 9 and (if k > 3 then w.n < 5 else (w.n < 5 or w.n < 5))", "n < 9 and (n < 5)"),
        ("(w.n > 90 implies w.n < 5) and (w.n > 90 implies w.n < 5) and w.n < 5", "n > 90 implies n < 5) and n < 5"),
        ("w.n < 5 and [1, 2].all(x => x > w.n and x > w.n)", "n < 5 and [1, 2].all(x => x > n)"),
    ] {
        let (test, ended) = pasted(&law(claim));
        assert!(test.contains(&format!("{asks};\n}}")), "{claim}: {test}");
        assert_eq!((ended.status, ended.diag.unwrap().code), (Status::Fail, "F-TEST"), "{test}");
    }
    // One that does not say `k` binds none.
    let (test, _) = pasted(&law("w.n < 5"));
    assert!(!test.contains("let k"), "{test}");
}

/// `s.event.is(put(by, to: b)) implies ..`: what follows speaks of what the call was given.
#[test]
fn a_name_that_a_premise_binds_is_what_it_was_there() {
    let text = "type User(name: Text);
type Rate = Decimal;
state owes: Map[Id[User], Int];
state rate: Decimal = 1.0;
rule put(by: 1..=9, to: Id[User]) -> Int = { owes[to] = (owes[to] else 0) + by; return owes[to]; }
rule set_rate(to: Decimal) = { rate = to; }
";
    let put = |claim: &str| format!("{text}law less(t: Trace[put]) = t.steps.all(s => {claim});");
    let event = "s.event.is(put(by, to: b)) implies s.after.owes[b] < by + 3";
    let (test, _) = pasted(&put(event));
    assert!(test.contains("  let b: Id[User] = Id(") && test.contains("\n  let by = "), "{test}");
    red(&put(event), "owes[b] < by + 3");
    red(&put("s.reply.is(Ok(left)) implies left == 0 and s.after.owes.size > 0"), "left == 0 and owes.size > 0");
    red(&put("s.event.is(put(_, to: b)) implies s.reply.is(Ok(_)) implies s.after.owes[b] < 3"), "owes[b] < 3");
    let rate = "law one(t: Trace[set_rate]) = t.steps.all(s => s.event.is(set_rate(to)) implies s.after.rate != to);";
    let (test, _) = pasted(&format!("{text}{rate}"));
    assert!(test.contains("\n  let to: Decimal = "), "{test}");
    // A name that the claim binds itself is none of these.
    red(
        &put("s.event.is(put(by, _)) implies s.after.owes.values.all(x => x < by + 2)"),
        "owes.values.all(x => x < by + 2)",
    );
}

#[test]
fn a_run_that_no_test_can_say_brings_none() {
    // This module can call `hold` and has no name for the state it writes.
    no_test(
        "use shop.stock.hold;
rule take() = { hold(1); }
law none(t: Trace[take]) = t.states.all(w => w.held == 0);",
    );
    // Here it has one for the basket, and none for what is in it.
    no_test(
        "use shop.stock.Basket;
state got: Int = 0;
rule take(b: Basket) = { got = got + (if b == b.with(fruit: b.fruit) then 1 else 2); }
law none(t: Trace[take]) = t.states.all(w => w.got == 0);",
    );
    // Neither has it the names of a template.
    no_test("use words;\nmeter Hall;\n");
    no_test("use words;\n@counted(0) state n: Int = 0;\n");
    // It asks something of what comes later, or of two runs.
    no_test(&format!("{COUNT}law soon(t: Trace[up]) = t.states.all(w => t.within(6s, z => z.n > 9));"));
    no_test(&format!("{COUNT}law alike(a: Trace[up], b: Trace[up]) = a.states.last.n == b.states.last.n;"));
    // The reply of a step that there is none of.
    no_test(&format!("{COUNT}law first(t: Trace[up]) = t.steps.first.reply.is(Ok(_));"));
    // Nobody is shown the value.
    no_test(
        "state told: List[Text] = [];
rule tell(@pii text: Text[1..=3]) = { told.push(\"told\"); }
law nobody(t: Trace[tell]) = t.states.all(w => w.told.size < 1);",
    );
}

#[test]
fn what_a_test_could_ask_and_none_is_written_for() {
    for law in [
        "low(t: Trace[up]) = t.steps.all(s => s.reply.is(Ok(_)) implies s.reply.is(Err(_)));",
        "few(t: Trace[up]) = t.steps.all(s => s.after.n < s.before.n + s.event.k);",
        "short(t: Trace[up]) = t.steps.size < 2;",
        "rises(t: Trace[up | down]) = t.states.last.n >= t.states.first.n;",
        "still(t: Trace[up]) = t.steps.all(s => s.before == s.after);",
    ] {
        no_test_yet(&format!("{COUNT}law {law}"));
    }
}

const PAID: &str = "state paid: Int = 0;
state sent: Int = 0;
event settled(n: Int);
rule pay(n: 1..=9) = { paid = paid + n; settled.emit(n); }
@on(settled) rule send(n: Int) = { sent = sent + n; }
";

/// The entries of an app write what the rules they call write, so a law over that state traces them too. A test in the module
/// of the law has no name for them.
#[test]
fn an_entry_of_an_app_is_what_it_calls() {
    let desk = "use m;\nuse cli;\n@on(cli(\"up\"))\nrule up(k: 1..=9) = { let n = m.up(k); out.line(\"{n}\"); }\n\
                @on(cli(\"again\"))\nrule again(k: 1..=9) = { m.up(k); m.up(k); }\n\
                app Desk(rules: [up, again]);\n";
    let count = COUNT.replace("rule up", "@uses(n.write)\npub rule up");
    let with = |law: &str| {
        let text = format!("{count}{law}");
        let c = shown_of(&all_checks(&text, Some(desk)).0);
        let test = c.test.clone().unwrap_or_else(|| panic!("no test: {c:?}"));
        let (all, warned) = all_checks(&format!("{text}\n{test}\n"), Some(desk));
        assert_eq!(warned, all_checks(&text, Some(desk)).1, "{test}");
        let ended = all.into_iter().find(|c| c.name.ends_with("_counterexample")).unwrap();
        assert_eq!((ended.status, ended.diag.unwrap().code), (Status::Fail, "F-TEST"), "{test}");
        (c.trace, test)
    };
    // Where the entry only passes on, the trace is of the rule itself.
    for law in [
        "law small(t: Trace[n]) = t.states.all(w => w.n < 5);",
        "law low(t: Trace[n]) = t.steps.all(s => s.after.n < s.before.n + 4);",
    ] {
        let (trace, test) = with(law);
        assert!(trace.iter().all(|call| call.starts_with("m.")), "{trace:?}");
        assert!(!test.contains("no name"), "{test}");
    }
    // Only an entry calls it twice in one step.
    let (trace, test) = with("law step(t: Trace[n]) = t.steps.all(s => s.after.n < s.before.n + 10);");
    assert!(trace.iter().any(|call| call.starts_with("desk.again(")), "{trace:?}");
    assert!(test.contains("  let before_n = n;\n  up(") && test.matches("  up(").count() == 2, "{test}");
}

/// An entry that comes to itself again through another rule: what that one calls is its own, and not the first entry's too.
#[test]
fn what_an_entry_calls_on_a_way_round_is_called_once() {
    let desk = "use m;\nuse cli;\n@on(cli(\"go\"))\nrule go(k: 0..=1) = { if k > 0 { twice(); } else { m.up(9); } }\n\
                rule twice() = { go(0); go(0); }\napp Desk(rules: [go]);\n";
    let count = COUNT.replace("rule up", "@uses(n.write)\npub rule up");
    let law = "law step(t: Trace[n]) = t.steps.all(s => s.after.n < s.before.n + 10);";
    let c = shown_of(&all_checks(&format!("{count}{law}"), Some(desk)).0);
    let test = c.test.clone().unwrap_or_else(|| panic!("no test: {c:?}"));
    assert_eq!(test.matches("  up(9)").count(), 2, "{test}");
}

/// The calls that a test makes in the place of an entry have other names, and the law may ask of the entry's own.
#[test]
fn what_is_asked_of_an_entry_is_not_asked_of_its_calls() {
    let desk = "use m;\nuse cli;\n@on(cli(\"again\"))\nrule again(k: 1..=9) = { m.up(k); m.up(k); }\napp Desk(rules: [again]);\n";
    let count = COUNT.replace("rule up", "@uses(n.write)\npub rule up");
    let shown = |law: &str| shown_of(&all_checks(&format!("{count}{law}"), Some(desk)).0);
    let c =
        shown("law step(t: Trace[n]) = t.steps.all(s => not s.event.is(up(_)) implies s.after.n < s.before.n + 10);");
    assert!(c.trace.iter().any(|call| call.starts_with("desk.again(")), "{c:?}");
    assert_eq!((c.test, c.yet), (None, false));
    let c = shown("law step(t: Trace[n]) = t.steps.all(s => s.event.is(up(_)) implies s.after.n < s.before.n + 4);");
    assert!(c.test.is_some_and(|test| test.matches("  up(").count() == 1));
}

/// Behind each call a test lets happen all it causes. A trace may stop before that, or do it in another order.
#[test]
fn what_a_call_causes_happens_in_a_test_too() {
    red(&format!("{PAID}law few(t: Trace[pay]) = t.states.all(w => w.sent < 5);"), "sent < 5");
    no_test(&format!("{PAID}law at_once(t: Trace[pay]) = t.states.all(w => w.paid == w.sent);"));
    // That it is another world does not matter where the law is false of it too.
    red(&format!("{PAID}law none(t: Trace[pay]) = t.states.all(w => w.paid < 1);"), "paid < 1");
    // The step that breaks it is no call of the test: before the call the state was as it is before that step.
    red(
        &format!("{PAID}law still(t: Trace[pay]) = t.steps.all(s => s.after.sent == s.before.sent);"),
        "sent == before_sent",
    );
    // Here it was not, and a test cannot look between the two.
    no_test(&format!(
        "{PAID}law ahead(t: Trace[pay]) = t.steps.all(s => s.before.paid - s.before.sent <= s.after.paid - s.after.sent);"
    ));
}

/// Whoever keeps one test and breaks the law again gets another name.
#[test]
fn the_name_is_free() {
    let text = format!("{COUNT}law small(t: Trace[up | down]) = t.states.all(w => w.n < 5);");
    let (first, _) = pasted(&text);
    let (second, _) = pasted(&format!("{text}\n{first}"));
    assert!(second.contains("test small_counterexample_2 = {"), "{second}");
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
    for (more, other, asks) in
        [("", "", "not on"), ("const at1: Int = 0;\n", "", "not on"), ("", ", at1: 1..=3", "not on or at1 > 3")]
    {
        let law = format!("law off(t: Trace[look]{other}) = t.steps.all(s => {});", asks.replace("on", "s.after.on"));
        let text = format!("{text}{more}{law}");
        let (test, _) = pasted(&text);
        let at = if text.contains("at1") { "at1_" } else { "at1" };
        assert!(test.contains(&format!("  var {at}: (Int, Bool) = (")), "{test}");
        assert!(test.contains(&format!("  turn(mut {at}, sure: ref sure1) -> 7;")), "{test}");
        red(&text, asks);
    }
}

/// The parameter `before_n` of the first call makes `before_n1`, and so does what the state `n1` was before the last step.
#[test]
fn no_two_places_of_a_test_have_one_name() {
    let text = "state on: Bool = false;
state n1: Int = 0;
rule turn(before_n: mut Int) -> Int = machine { before_n = 7; on = true; return 7; }
rule look() = { n1 = n1 + 1; }
law still(t: Trace[look]) = t.steps.all(s => not s.after.on or s.after.n1 == s.before.n1);";
    let (test, _) = pasted(text);
    assert!(test.contains("  var before_n1: Int = ") && test.contains("  let before_n1_ = n1;"), "{test}");
    red(text, "not on or n1 == before_n1_");
}

/// Rules of two modules that are called alike have their module with them in the head of a law, the others their name.
#[test]
fn a_law_says_whose_rule_it_runs_where_two_are_called_alike() {
    let text = "use shop.stock;

rule hold(n: Int) = { stock.hold(n); }
rule rest() = { stock.hold(0); }
law any(t: Trace[stock.hold | hold | rest]) = t.steps.all(s => s.after.held >= s.before.held);";
    let (all, _) = checks(text);
    let law = all.iter().find(|c| c.decl == "m.any").unwrap();
    assert_eq!(law.label, "(t: Trace[shop.stock.hold | m.hold | rest])");
}
