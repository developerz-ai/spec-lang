//! What an editor sees of the checks: how each does, a word to run it, and what broke it where it stands.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use spec_lang_wire::Json;
use support::{Editor, get, range};

const CARDS: &str = "\
type Person = Ana | Bob;

state cards: Map[Person, Int];

rule buy(who: Person) = {
  cards[who] = (cards[who] else 0) + 1;
}

@guard(from in cards and to in cards else NoCard)
rule join(from: Person, to: Person) = {
  cards[to] = cards[to] + cards[from];
  cards.remove(from);
}

@cases(1 -> 3, 2 -> 6)
pub fn price(cups: Int) -> Int = cups * 3;

law no_stamp_is_lost(t: Trace[join]) =
  t.steps.all(s => s.after.cards.values.sum() == s.before.cards.values.sum());

test bought = {
  buy(Ana);
  cards -> Map(Ana -> 1);
}
";
const AT: &str = "cards.slg";

/// The titles of the lenses, by the line each is on.
fn lenses(e: &mut Editor) -> Vec<String> {
    let doc = format!(r#"{{"textDocument":{{"uri":"{}"}}}}"#, e.uri(AT));
    let all = e.ask("textDocument/codeLens", &doc).unwrap();
    let one = |l: &Json| {
        let line = get(l, "range/start/line").as_int().unwrap();
        assert_eq!(get(l, "command/command").as_str(), Some("spec-lang.run"));
        format!("{line} {}", get(l, "command/title").as_str().unwrap())
    };
    all.as_arr().unwrap().iter().map(one).collect()
}

fn run(e: &mut Editor, decl: &str) -> Result<Json, Json> {
    let uri = e.uri(AT);
    e.ask("workspace/executeCommand", &format!(r#"{{"command":"spec-lang.run","arguments":["{uri}","{decl}"]}}"#))
}

#[test]
fn a_check_says_how_it_does_and_runs_when_asked() {
    let mut e = Editor::open_on("lens", &[(AT, CARDS)]);
    e.open(AT);
    e.shows(AT, &["F-LAW 18:2-18:77"]);
    // The last check of all may end after the law was found red.
    while lenses(&mut e).iter().any(|l| l.contains("running")) {}
    assert_eq!(lenses(&mut e), ["15 2 checks pass", "17 fails", "20 passes, example"]);

    // A text that is not saved: nothing is known of it, and one check is asked for.
    let mended = CARDS.replace("@guard(", "@guard(from != to else SameCard)\n@guard(").replace("cups * 3", "cups * 4");
    e.change(AT, &mended);
    e.shows(AT, &[]);
    assert_eq!(lenses(&mut e), ["16 run 2 checks", "18 run 1 check", "21 run 1 check"]);
    assert_eq!(run(&mut e, "cards.no_stamp_is_lost").unwrap(), Json::Null);
    while lenses(&mut e)[1].contains("run") {}
    let law = lenses(&mut e)[1].clone();
    assert!(law.starts_with("18 passes, sampled(200 traces"), "{law}");
    assert_eq!(lenses(&mut e)[0], "16 run 2 checks", "nobody asked for it");
    run(&mut e, "cards.price").unwrap();
    e.shows(AT, &["F-CASE 15:7-15:13", "F-CASE 15:15-15:21"]);
    assert_eq!(lenses(&mut e)[0], "16 2 of 2 checks fail");
    // Asked again, what was found is not there twice.
    run(&mut e, "cards.price").unwrap();
    while lenses(&mut e)[0].contains("run") {}
    e.shows(AT, &["F-CASE 15:7-15:13", "F-CASE 15:15-15:21"]);
}

#[test]
fn what_cannot_run_says_why() {
    let mut e = Editor::open_on("lens-wrong", &[(AT, CARDS)]);
    e.open(AT);
    let why = |e: &mut Editor, decl: &str| {
        let refused = run(e, decl).unwrap_err();
        get(&refused, "message").as_str().unwrap().to_string()
    };
    assert_eq!(why(&mut e, "cards.nobody"), "nothing is called cards.nobody");
    e.change(AT, &CARDS.replace("cups * 3", "cups * thrice"));
    assert!(why(&mut e, "cards.price").contains("the program has errors"));
    let other = e.ask("workspace/executeCommand", r#"{"command":"rm"}"#).unwrap_err();
    assert!(get(&other, "message").as_str().unwrap().contains("no `rm` with such arguments"));
}

/// The law shows the calls that break it, and one action keeps them as a test below it.
#[test]
fn a_counterexample_stands_at_its_law() {
    let mut e = Editor::open_on("keep", &[(AT, CARDS)]);
    e.open(AT);
    let shown = e.shows(AT, &["F-LAW 18:2-18:77"]);
    let said = get(&shown[0], "message").as_str().unwrap();
    for part in
        ["\nstart: cards.cards = Map(", "\ncall 1: cards.join(", "   <- broke here\n", "\nchanged: cards.cards["]
    {
        assert!(said.contains(part), "{part:?} in {said}");
    }
    let at =
        r#""range":{"start":{"line":18,"character":4},"end":{"line":18,"character":4}},"context":{"diagnostics":[]}"#;
    let params = format!(r#"{{"textDocument":{{"uri":"{}"}},{at}}}"#, e.uri(AT));
    let actions = e.ask("textDocument/codeAction", &params).unwrap();
    let keep = actions.as_arr().unwrap().iter().find(|a| get(a, "title").as_str() == Some("Keep this run as a test"));
    let text = e.applied(get(keep.unwrap(), "edit"))[AT].clone();
    let below = "s.before.cards.values.sum());\n\n@given(";
    let or_reached = "s.before.cards.values.sum());\n\ntest no_stamp_is_lost_counterexample = {\n";
    assert!(text.contains(below) || text.contains(or_reached), "{text}");
    e.change(AT, &text);
    e.save(AT);
    // Red twice: the law, and the test at its `assert`.
    let line = text.lines().position(|l| l.starts_with("  assert ")).unwrap();
    let assert = text.lines().nth(line).unwrap();
    let place = format!("F-TEST {line}:9-{line}:{}", assert.len() - 1);
    e.shows(AT, &["F-LAW 18:2-18:77", &place]);
}

/// A law whose runs take long is red in the editor before the smallest case is found, and then once, with that one.
#[test]
fn a_law_is_red_before_its_counterexample_is_small() {
    let text = "state total: Int = 0;\nrule add(k: 1..=9) = { total = total + k; }\n\
        fn slowly(n: Int) -> Int = {\n  var at = 0;\n  for _ in 1..=60_000 { at = n; }\n  return at;\n}\n\
        law low(t: Trace[add]) = slowly(t.states.last.total) <= 20;\n";
    let mut e = Editor::open_on("red-before", &[(AT, text)]);
    e.open(AT);
    // One each time, whatever it says of the law.
    let says = |e: &mut Editor| get(&e.shows(AT, &["F-LAW 7:25-7:58"])[0], "message").as_str().unwrap().to_string();
    let first = says(&mut e);
    assert!(first.contains("is false on trace ") && first.contains("a smaller case is looked for"), "{first}");
    while says(&mut e).contains("a smaller case is looked for") {
        e.hear();
    }
    let last = says(&mut e);
    assert!(last.contains("\nstart: cards.total"), "{last}");
}

/// A run may still be at work on a text that is gone. What it finds is told to nobody.
#[test]
fn nobody_hears_of_a_text_that_is_gone() {
    let text = |most: &str| {
        format!(
            "fn slowly(n: Int) -> Int = {{\n  var at = 0;\n  for _ in 1..=20_000 {{ at = n; }}\n  return at;\n}}\n\
             test first(n: 0..=9) = {{ assert slowly(n) >= 0; }}\n\
             test second(n: 0..=9) = {{ assert slowly(n) <= {most}; }}\n"
        )
    };
    let mut e = Editor::open_on("gone", &[(AT, &text("8"))]);
    e.open(AT);
    e.change(AT, &text("9"));
    e.save(AT);
    while lenses(&mut e).iter().any(|l| !l.contains("passes")) {
        e.hear();
    }
    e.shows(AT, &[]);
}

/// An editor that can draw its lenses anew is asked to when checks have ended.
#[test]
fn the_lenses_are_drawn_anew() {
    let mut e = Editor::new("refresh", &[(AT, CARDS)]);
    let folder = e.uri("");
    let can = r#"{"workspace":{"codeLens":{"refreshSupport":true}}}"#;
    let hello = format!(r#"{{"processId":null,"rootUri":"{folder}","capabilities":{can}}}"#);
    let offers = e.ask("initialize", &hello).unwrap();
    let commands = get(&offers, "capabilities/executeCommandProvider/commands");
    // Editors call them by these names, and their extensions are not updated together with the server.
    let named = ["run", "pin", "fill", "move", "cover", "story", "diagram"].map(|name| format!("spec-lang.{name}"));
    assert_eq!(commands, &Json::from_iter(named));
    e.tell("initialized", "{}");
    e.open(AT);
    let shown = e.shows(AT, &["F-LAW 18:2-18:77"]);
    assert_eq!(range(get(&shown[0], "range")), "18:2-18:77");
    while e.asked.is_empty() {
        e.hear();
    }
    assert!(e.asked.iter().all(|asked| get(asked, "method").as_str() == Some("workspace/codeLens/refresh")));
}
