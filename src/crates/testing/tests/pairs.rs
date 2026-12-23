//! Laws over two traces: what the second of them is, what such a law finds, and what its report counts.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_diag::contract::Counterexample;
use spec_lang_ir::load_sources;
use spec_lang_testing::{Check, CheckResult, Config, Evidence, Found, Pairs, Runner, Since, Status, checks, run_all};
use spec_lang_types::Checked;

fn program(text: &str) -> Checked {
    let p = load_sources(vec![("m".into(), "m.slg".into(), text.into())]).unwrap_or_else(|e| panic!("{}", e.render()));
    Checked::typed(p).unwrap()
}

fn law(text: &str) -> CheckResult {
    run_all(&program(text), Config::default()).checks.pop().unwrap()
}

fn pairs(c: &CheckResult) -> (u32, Pairs) {
    let Evidence::Traces(traces) = &c.evidence else { panic!("{:?}", c.evidence) };
    (traces.judged, traces.pairs.unwrap())
}

/// Bills of several organisations, and what each is told: `open` and `look` are the answers.
fn desk(open: &str, look: &str) -> String {
    format!(
        "type Org = 1..=4;
        type No = 1..=9;
        type Ref(org: Org, no: No);
        state totals: Map[Ref, 1..=99];
        @guard(not (Ref(by, no: no) in totals) else Taken)
        rule bill(by: Org, no: No, total: 1..=99) = {{ totals[Ref(by, no: no)] = total; }}
        @guard(Ref(by, no: no) in totals else NotFound)
        rule pay(by: Org, no: No) = {{ totals.remove(Ref(by, no: no)); }}
        rule open(by: Org) -> Int = {open};
        rule look(by: Org, no: No) -> Int = {look};
        fn same_calls(a: Trace[bill | pay | open | look], b: Trace[bill | pay | open | look], o: Org) -> Bool =
          a.steps.filter(it.event.by == o).map(it.event) == b.steps.filter(it.event.by == o).map(it.event);
        fn same_replies(a: Trace[bill | pay | open | look], b: Trace[bill | pay | open | look], o: Org) -> Bool =
          a.steps.filter(it.event.by == o).map(it.reply) == b.steps.filter(it.event.by == o).map(it.reply);
        law isolated(a: Trace[bill | pay | open | look], b: Trace[bill | pay | open | look], o: Org) = same_calls(a, b, o) implies same_replies(a, b, o);"
    )
}

const OPEN: &str = "totals.keys.filter(it.org == by).size";
const LOOK: &str = "totals.get(Ref(by, no: no)) else 0";

#[test]
fn who_is_told_only_of_its_own_is_isolated() {
    let c = law(&desk(OPEN, LOOK));
    assert_eq!(c.status, Status::Pass, "{:?}", c.diag);
    let (judged, Pairs { met }) = pairs(&c);
    assert_eq!(judged, 200);
    // The claim was asked, and not of every pair.
    assert!(met.is_some_and(|met| met > 100 && met < 200), "{met:?} of {judged}");
    assert!(!c.vacuous && c.unmet.is_empty());
}

/// What tells one organisation of the others: how many there are, the highest of all, where its own stands among them,
/// whether a number is somebody's.
#[test]
fn each_leak_is_found_and_shown_with_as_few_calls_as_it_takes() {
    let leaks = [
        (desk("totals.size", LOOK), "count"),
        (desk("totals.values.max() else 0", LOOK), "highest"),
        (desk(OPEN, "totals.keys.filter(it.no < no).size"), "order"),
        (desk(OPEN, "if totals.keys.any(it.no == no) then 1 else 0"), "exists"),
    ];
    for (text, leak) in leaks {
        let c = law(&text);
        assert_eq!(c.status, Status::Fail, "{leak}");
        let shown = c.diag.unwrap().counterexample.unwrap();
        // One makes a call that the other does not, and both ask.
        assert_eq!((shown.trace.len(), shown.broke_at), (3, 3), "{leak}: {:?}", shown.trace);
        let [does, asks_a, asks_b] = &shown.trace[..] else { panic!("{leak}") };
        assert!(does.contains("bill(") || does.contains("pay("), "{leak}: {does}");
        let of = |line: &str| line.split_once(": ").unwrap().1.split(" -> ").next().unwrap().to_string();
        assert!(asks_a.starts_with("a: ") && asks_b.starts_with("b: ") && of(asks_a) == of(asks_b), "{leak}");
    }
}

fn shown(c: CheckResult) -> Counterexample {
    c.diag.unwrap().counterexample.unwrap()
}

#[test]
fn a_counterexample_is_both_runs_side_by_side_and_a_test_for_each() {
    let c = shown(law("
        state n: Int = 0;
        rule up() = { n = n + 1; }
        rule read(by: 1..=2) -> Int = n;
        law same(a: Trace[up | read], b: Trace[up | read]) =
          a.steps.filter(it.event.is(read(_))).map(it.event) == b.steps.filter(it.event.is(read(_))).map(it.event)
            implies a.steps.filter(it.event.is(read(_))).map(it.reply)
              == b.steps.filter(it.event.is(read(_))).map(it.reply);
    "));
    let (more, less) = if c.trace[0].starts_with("a: ") { ("a", "b") } else { ("b", "a") };
    let mut want =
        vec![format!("{more}: m.up();"), format!("{more}: m.read(1) -> 1;"), format!("{less}: m.read(1) -> 0;")];
    want[1..].sort();
    assert_eq!(c.trace, want);
    let test =
        |side: &str, body: &str| format!("test same_counterexample_{side} = {{\n  // the trace starts here\n{body}}}");
    let (one, other) = (test(more, "  up();\n  read(1) -> 1;\n"), test(less, "  read(1) -> 0;\n"));
    let both = if more == "a" { [one, other] } else { [other, one] };
    let want = format!("// Both hold as the program is, and `same` says that one should not.\n{}", both.join("\n\n"));
    assert_eq!(c.test, want);
}

/// A trace is any finite one, so two of them are any two.
#[test]
fn a_law_is_asked_of_two_runs_as_far_as_they_had_come_after_each_turn() {
    const UP: &str = "state n: Int = 0; rule up(k: 0..=9) = { n = n + k; }";
    let forty = shown(law(&format!("{UP} law forty(a: Trace[up], b: Trace[up]) = a.steps.size == 40;")));
    assert_eq!((forty.broke_at, forty.trace.len()), (0, 0));
    let differ = "law differ(a: Trace[up], b: Trace[up]) = a.steps.size != b.steps.size or a.steps.size == 0;";
    assert_eq!(shown(law(&format!("{UP} {differ}"))).trace, ["a, b: m.up(0);"]);
}

/// Before two runs part each is like the other, and that is no case of what a law waits for.
#[test]
fn a_premise_that_only_two_equal_runs_meet_is_not_met() {
    let c = law("
        state n: Int = 0;
        rule up(k: 0..=9) = { n = n + k; }
        law same_end(a: Trace[up], b: Trace[up]) =
          a.steps.map(it.event) == b.steps.map(it.event) implies a.states.last.n == b.states.last.n;
    ");
    assert_eq!((c.status, c.vacuous, pairs(&c).1.met), (Status::Pass, true, Some(0)));
}

/// What somebody rolls is the same in both runs, whoever rolled in between: a call draws from its own row.
#[test]
fn what_others_draw_changes_no_draw() {
    let text = "
        state n: Int = 0;
        rule up() = { n = n + 1; }
        rule roll(by: 1..=3) -> Int = random.int(0..=999_999);
        law isolated(a: Trace[up | roll], b: Trace[up | roll], o: 1..=3) =
          a.steps.filter(it.event.is(roll(o))).size == b.steps.filter(it.event.is(roll(o))).size
            implies a.steps.filter(it.event.is(roll(o))).map(it.reply)
              == b.steps.filter(it.event.is(roll(o))).map(it.reply);
    ";
    let c = law(text);
    assert_eq!(c.status, Status::Pass, "{:?}", c.diag);
    assert!(pairs(&c).1.met.unwrap() > 100);
    // And two rolls of one run are two: a law that says otherwise is false.
    let twice = "law once(a: Trace[up | roll], b: Trace[up | roll]) =
        a.steps.filter(it.event.is(roll(1))).size == 2 and b.steps.size > 0
          implies a.steps.filter(it.event.is(roll(1))).map(it.reply).distinct().size == 1;";
    let c = shown(law(&format!("{text}\n{twice}")));
    assert!(c.trace.iter().any(|line| line.contains("random.seed(")), "{:?}", c.trace);
}

/// `Id.fresh()` counts what a world has made, so with one count for all the ids of one would tell how many the others took.
#[test]
fn a_fresh_id_is_the_same_in_both_runs_and_no_other_is_it() {
    let desk = "
        type Row(by: 1..=3);
        state rows: Map[Id[Row], Row];
        @uses(rows.write, random.read)
        rule make(by: 1..=3, twice: Bool) -> Id[Row] = {
          let id = Id.fresh();
          rows[id] = Row(by);
          if twice { rows[Id.fresh()] = Row(by); }
          return id;
        }
        law own_ids(a: Trace[make], b: Trace[make], o: 1..=3) =
          a.steps.filter(it.event.by == o).map(it.event) == b.steps.filter(it.event.by == o).map(it.event) implies
          a.steps.filter(it.event.by == o).map(it.reply) == b.steps.filter(it.event.by == o).map(it.reply);
        law none_twice(a: Trace[make], b: Trace[make]) =
          a.steps.all(s => s.after.rows.size == s.before.rows.size + (if s.event.twice then 2 else 1)) and
          b.steps.all(s => s.after.rows.size == s.before.rows.size + (if s.event.twice then 2 else 1));";
    for c in run_all(&program(desk), Config::default()).checks {
        assert_eq!(c.status, Status::Pass, "{}: {:?}", c.decl, c.diag);
        assert_eq!(pairs(&c).0, 200);
    }
}

/// What was kept of a counterexample says the same again, and nothing once the program is mended.
#[test]
fn a_kept_pair_is_tried_again() {
    let (broken, mended) = (program(&desk("totals.size", LOOK)), program(&desk(OPEN, LOOK)));
    let check = |p: &Checked| *checks(&p.prog).iter().find(|c| matches!(c, Check::Law(_))).unwrap();
    let judged = Runner::new(&broken, Config::default()).check(check(&broken));
    let kept = judged.found.as_ref().unwrap().json(&broken.prog).unwrap();
    let read = |p: &Checked| Found::read(&p.prog, check(p), &kept).unwrap();
    let again = Runner::new(&broken, Config::default()).again(check(&broken), read(&broken), Since::Nothing).unwrap();
    assert_eq!(shown(again.check), shown(judged.check));
    assert!(Runner::new(&mended, Config::default()).again(check(&mended), read(&mended), Since::Edits).is_none());
}

/// Two calls that differ in what is not shown are two lines, though they read alike; and such a pair is kept in no file.
#[test]
fn what_differs_and_is_hidden_is_not_one_call_of_both() {
    let text = |label: &str| {
        format!(
            "state n: Int = 0;
            rule put({label} t: Text) = {{ n = n + 1; }}
            law law_(a: Trace[put], b: Trace[put]) =
                a.steps.size == b.steps.size implies a.steps.map(it.event) == b.steps.map(it.event);"
        )
    };
    let found = |label: &str| {
        let p = program(&text(label));
        let judged = Runner::new(&p, Config::default()).check(checks(&p.prog).pop().unwrap());
        let (case, found) = (judged.check.diag.unwrap().counterexample.unwrap(), judged.found.unwrap());
        (case.trace, found.is_said(&p.prog, checks(&p.prog).pop().unwrap()))
    };
    let (trace, is_said) = found("@secret");
    assert!(!is_said && trace.iter().any(|l| l == "a: m.put(?secret);"), "{trace:?}");
    assert!(trace.iter().any(|l| l == "b: m.put(?secret);"), "{trace:?}");
    assert!(found("").1);
}
