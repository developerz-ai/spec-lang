//! A diagnostic that knows everything the contract of `07-agent-loop.md` asks for, in both renderings.

#![allow(clippy::unwrap_used)]

use spec_lang_diag::contract::*;
use spec_lang_diag::{Diag, Edit, Severity, family};
use spec_lang_syntax::{SourceFile, SourceMap, Span};
use spec_lang_wire::Json;

const SOURCE: &str = "\
law conserved(t: Trace[transfer]) = t.steps.all(same(it));
@guard(amount <= accounts[from] else Insufficient)
rule transfer(from: Id, to: Id, amount: Cents) = { move(from, to, amount); }
";

/// The span of `what` in the source.
fn at(file: spec_lang_syntax::FileId, what: &str) -> Span {
    let lo = SOURCE.find(what).unwrap();
    Span::new(file, lo as u32, (lo + what.len()) as u32)
}

/// The example of `06-logic-and-tests.md`: money made by a transfer to oneself.
fn conserved() -> (SourceMap, Diag) {
    let mut map = SourceMap::new();
    let file = map.add(SourceFile::new("bank.slg", SOURCE, 1));
    let strings = |xs: &[&str]| xs.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let guard = at(file, "@guard");
    let mut d = Diag::new(Severity::Failure, "F-LAW", "law conserved is false")
        .with_span(at(file, "t.steps.all(same(it))"))
        .with_decl("bank.conserved")
        .with_note("seed 7")
        .taught();
    d.input = Some("transfer(#1, to: #1, amount: 1)".into());
    d.counterexample = Some(Counterexample {
        replay: Replay::By("c:7d41".into()),
        start: Start {
            world: vec![("bank.accounts".into(), "{#1: 1}".into())],
            reached: Reached::By(strings(&["deposit(#1, amount: 1)"])),
        },
        trace: strings(&["transfer(#1, to: #1, amount: 1)"]),
        broke_at: 1,
        changed: strings(&["bank.accounts[#1]: 1 -> 2"]),
        with: vec![("n".into(), "3".into())],
        shrunk: (9, 1),
        test: "test conserved_counterexample = {\n  deposit(#1, amount: 1);\n}".into(),
    });
    d.suspects = vec![
        Suspect { kind: SuspectKind::Body, decl: "bank.transfer".into() },
        Suspect { kind: SuspectKind::Law, decl: "bank.conserved".into() },
    ];
    d.fixes = vec![Fix {
        does: "refuses it".into(),
        edits: vec![Edit { span: Span { hi: guard.lo, ..guard }, text: "@guard(from != to else Same)\n".into() }],
        effect: Effect::Strengthens,
        checked: Checked { green: 7, red: 0, breaks: strings(&["bank.sweep"]) },
    }];
    d.refused = Some(Fix {
        does: "asks for less".into(),
        edits: vec![Edit {
            span: at(file, "law conserved(t: Trace[transfer]) = t.steps.all(same(it));"),
            text: String::new(),
        }],
        effect: Effect::Weakens,
        checked: Checked { green: 6, red: 1, breaks: vec![] },
    });
    d.otherwise = Some("land --dispute conserved".into());
    d.evidence = Some(Evidence { before: "sampled".into(), after: "refuted".into(), trusts: strings(&["engine"]) });
    d.owner = Some("the owner of conserved".into());
    d.hole = Some(Hole { name: "rest".into(), live: vec![("a".into(), "1".into()), ("b".into(), "2".into())] });
    d.related = strings(&["bank.keeps_all", "bank.round_trip"]);
    d.cost = Some(Cost { ran: 3, cached: 32, steps: 10_422, dropped: 2, untried: 5 });
    (map, d)
}

#[test]
fn text_says_what_somebody_can_use() {
    let (map, d) = conserved();
    let lesson = d.lesson.unwrap();
    let form: String = lesson.form.lines().map(|l| format!("       {l}\n")).collect();
    let want = format!(
        "\
failure[F-LAW]: law conserved is false
  --> bank.slg:1:37-1:58  in bank.conserved
  |
1 | law conserved(t: Trace[transfer]) = t.steps.all(same(it));
  |                                     ^^^^^^^^^^^^^^^^^^^^^
   = input: transfer(#1, to: #1, amount: 1)
   = counterexample, shrunk from 9 calls to 1 call, c:7d41
       start    bank.accounts = {{#1: 1}}
       reached  deposit(#1, amount: 1)
       with     n = 3
       call 1   transfer(#1, to: #1, amount: 1)   <- broke here
       changed  bank.accounts[#1]: 1 -> 2
       as a test:
         test conserved_counterexample = {{
           deposit(#1, amount: 1);
         }}
   = one of these is wrong: body bank.transfer, law bank.conserved
   = fix: refuses it: insert `@guard(from != to else Same)` at 2:1 (strengthens; 7 checks green; no longer compile: bank.sweep)
   = not: asks for less: delete `law conserved(t: Trace[transfer]) = t.steps.all(same(it));` (weakens; 6 checks green, 1 red)
   = otherwise: land --dispute conserved
   = evidence: sampled -> refuted, trusts engine
   = who decides: the owner of conserved
   = hole: ?rest, where a = 1, b = 2
   = card: {}
{form}   = the same cause: bank.keeps_all, bank.round_trip
   = seed 7
",
        lesson.card
    );
    assert_eq!(d.human(&map), want);
}

#[test]
fn a_search_that_found_nothing_says_how_hard_it_looked() {
    let (map, mut d) = conserved();
    d.fixes.clear();
    let cut = "   = no small change mends it so far: 2 were tried; 5 more were not, to keep the search short\n";
    assert!(d.human(&map).contains(cut));
    d.cost = Some(Cost { untried: 0, ..d.cost.unwrap() });
    assert!(d.human(&map).contains("   = no small change mends it: 2 were tried\n"));
    d.cost = Some(Cost { dropped: 0, ..d.cost.unwrap() });
    assert!(!d.human(&map).contains("no small change"));
}

#[test]
fn json_says_all_of_it() {
    let (map, d) = conserved();
    let lesson = d.lesson.unwrap();
    let place = |l1: u32, c1: u32, l2: u32, c2: u32| {
        format!(r#"{{"file":"bank.slg","start":{{"line":{l1},"col":{c1}}},"end":{{"line":{l2},"col":{c2}}}}}"#)
    };
    let want = [
        format!(r#"{{"severity":"failure","code":"F-LAW","family":"{}","#, family("F-LAW")),
        r#""message":"law conserved is false","#.to_string(),
        format!(r#""span":{},"decl":"bank.conserved","#, place(1, 37, 1, 58)),
        r##""input":"transfer(#1, to: #1, amount: 1)","counterexample":{"replay":"c:7d41","shrunk":[9,1],"##
            .to_string(),
        r##""start":{"world":{"bank.accounts":"{#1: 1}"},"reached":["deposit(#1, amount: 1)"]},"##.to_string(),
        r##""trace":["transfer(#1, to: #1, amount: 1)"],"brokeAt":1,"changed":["bank.accounts[#1]: 1 -> 2"],"##
            .to_string(),
        r##""with":{"n":"3"},"test":"test conserved_counterexample = {\n  deposit(#1, amount: 1);\n}"},"##.to_string(),
        r#""suspects":[{"kind":"body","decl":"bank.transfer"},{"kind":"law","decl":"bank.conserved"}],"#.to_string(),
        r#""edits":[],"alternatives":[],"#.to_string(),
        format!(
            r#""fixes":[{{"does":"refuses it","edits":[{{"at":{},"text":"@guard(from != to else Same)\n"}}],"#,
            place(2, 1, 2, 1)
        ),
        r#""effect":"strengthens","checked":{"green":7,"red":0,"breaks":["bank.sweep"]}}],"#.to_string(),
        format!(r#""refused":{{"does":"asks for less","edits":[{{"at":{},"text":""}}],"#, place(1, 1, 1, 59)),
        r#""effect":"weakens","checked":{"green":6,"red":1,"breaks":[]}},"#.to_string(),
        r#""otherwise":"land --dispute conserved","#.to_string(),
        r#""evidence":{"before":"sampled","after":"refuted","trusts":["engine"]},"#.to_string(),
        r#""cost":{"ran":3,"cached":32,"steps":10422,"dropped":2,"untried":5},"#.to_string(),
        r#""owner":"the owner of conserved","hole":{"name":"rest","live":{"a":"1","b":"2"}},"#.to_string(),
        format!(r#""lesson":{{"card":{},"form":{}}},"#, Json::from(lesson.card), Json::from(lesson.form)),
        r#""related":["bank.keeps_all","bank.round_trip"],"notes":["seed 7"]}"#.to_string(),
    ];
    assert_eq!(d.json(&map).to_string(), want.concat());
}

/// `start` says which calls reach its first world, or that none was found.
#[test]
fn a_start_says_how_it_is_reached() {
    let (map, mut d) = conserved();
    let cases = [
        (Reached::By(vec![]), "the initial world", r#""reached":[]"#),
        (
            Reached::NotFound { within: "bounded(6)".into() },
            "none found, bounded(6)",
            r#""reached":"none found, bounded(6)""#,
        ),
        (Reached::NotSearched, "not searched", r#""reached":"not searched""#),
        (Reached::Given, "the world of the `@given`", r#""reached":"the world of the `@given`""#),
    ];
    for (reached, text, json) in cases {
        let c = d.counterexample.as_mut().unwrap();
        c.start.reached = reached;
        c.broke_at = 0;
        let human = d.human(&map);
        assert!(human.contains(&format!("\n       reached  {text}\n")), "{human}");
        assert!(human.contains("\n       broke    already at the start\n") && !human.contains("<- broke"), "{human}");
        assert!(d.json(&map).to_string().contains(json), "{json}");
    }
}
