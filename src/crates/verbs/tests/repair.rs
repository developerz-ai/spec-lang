//! What is offered to mend a red check was run, and mends it.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_cache::{Store, Tested};
use spec_lang_diag::contract::{Effect, Fix};
use spec_lang_testing::{Config, Status};
use spec_lang_types::Checked;
use spec_lang_verbs::repair::{Among, repair};
use spec_lang_verbs::test::Suite;
use spec_lang_verbs::{Loaded, Overlay, Project};
use std::fs;
use std::path::{Path, PathBuf};

const CONFIG: Config = Config {
    seed: 0,
    runs: 100,
    traces: 200,
    steps: 40,
    prefix: 10,
    reached_only: false,
    verdict_only: false,
    jobs: 4,
    closures_after: Some(12),
    kept: 256 << 20,
    digests: false,
};

fn place(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("repair-{name}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A program, and its report with what mends it.
fn repaired(dir: &Path) -> (Loaded<Checked>, Tested) {
    let project = Project::open(dir).unwrap();
    let loaded = project.check(&Overlay::new()).unwrap_or_else(|e| panic!("{:?}", e.errors()));
    let suite = Suite::of(loaded, false);
    let mut tested = suite.run(CONFIG, &Store::Off);
    repair(&project, &suite.loaded, &mut tested.report.checks, Among::All, CONFIG, &Store::Off, &|| false);
    (suite.loaded, tested)
}

fn program(name: &str, text: &str) -> (Loaded<Checked>, Tested) {
    let dir = place(name);
    fs::write(dir.join("m.slg"), text).unwrap();
    repaired(&dir)
}

fn does(fixes: &[Fix]) -> Vec<&str> {
    fixes.iter().map(|f| f.does.as_str()).collect()
}

/// The search ends between two lots of edits once somebody has saved another program.
#[test]
fn nobody_mends_what_nobody_waits_for() {
    let dir = place("unwanted");
    fs::write(dir.join("m.slg"), "fn twice(n: Int) -> Int = n * 3;\ntest two = { assert twice(2) == 4; }\n").unwrap();
    let project = Project::open(&dir).unwrap();
    let suite = Suite::of(project.check(&Overlay::new()).unwrap_or_else(|e| panic!("{:?}", e.errors())), false);
    let red = suite.run(CONFIG, &Store::Off).report.checks;
    let mends = |is_over: bool| {
        let mut checks = red.clone();
        repair(&project, &suite.loaded, &mut checks, Among::All, CONFIG, &Store::Off, &|| is_over);
        checks[0].diag.as_ref().unwrap().fixes.len()
    };
    assert!(mends(false) > 0);
    assert_eq!(mends(true), 0);
}

/// The invitation of docs/idea/07-agent-loop.md: the guard lets one day too many in.
#[test]
fn the_edge_of_a_guard() {
    let (_, tested) = program(
        "guard",
        "state members: Set[Int];
@guard(day <= 7 else Gone)
rule accept(by: Int, day: Int) = { members.insert(by); }
test open_on_day_six = { accept(1, day: 6); assert members.size == 1; }
test closed_from_day_seven = { accept(1, day: 7) -> fail Gone; }
law late_is_nothing(t: Trace[accept]) = t.steps.all(s => s.event.day >= 7 implies s.after == s.before);
",
    );
    let [open, closed, law] = &tested.report.checks[..] else { panic!("three checks") };
    assert_eq!((open.status, closed.status, law.status), (Status::Pass, Status::Fail, Status::Fail));
    let d = closed.diag.as_ref().unwrap();
    // `7` as `6` says the same of whole days.
    assert_eq!(does(&d.fixes), ["`<` for `<=` in m.accept", "`6` for `7` in m.accept"]);
    let first = &d.fixes[0];
    assert_eq!((first.effect, first.checked.green, first.checked.red), (Effect::Unknown, 3, 0));
    assert_eq!(d.related, ["m.late_is_nothing"]);
    // The edit that asks for less is named, and not among the fixes.
    let refused = d.refused.as_ref().unwrap();
    assert_eq!((refused.does.as_str(), refused.effect), ("the example asks for `()`", Effect::Weakens));
    let notes = &law.diag.as_ref().unwrap().notes;
    assert!(notes.iter().any(|n| n == "the first fix of m.closed_from_day_seven mends this too"), "{notes:?}");
}

#[test]
fn a_fix_that_breaks_what_held_is_dropped() {
    let (_, tested) = program(
        "breaks",
        "@cases(1 -> 2, 2 -> 4, 3 -> 9)
pub fn f(n: Int) -> Int = n + n;
",
    );
    let d = tested.report.checks[2].diag.as_ref().unwrap();
    assert_eq!((d.fixes.len(), d.cost.unwrap().dropped), (0, 2), "3 * 3 is 9, and 1 * 1 is not 2: {d:?}");
}

/// A law is true of a rule that refuses everybody. That is no way to make it true.
#[test]
fn a_rule_is_not_mended_by_refusing_all() {
    let (_, tested) = program(
        "refuses",
        "state n: Int = 0;
@guard(n >= 0 else No)
rule up(by: 0..=9) = { n = n + by; }
law still(t: Trace[up]) = t.states.all(w => w.n == 0);
",
    );
    let d = tested.report.checks[0].diag.as_ref().unwrap();
    assert_eq!(does(&d.fixes), ["`*` for `+` in m.up"], "the guard is always true, and `n < 0` never");
}

/// Edits of a loop's counter make loops without an end. Each stops at the steps it may take.
#[test]
fn a_search_ends() {
    let (_, tested) = program(
        "loop",
        "fn merge(xs: List[Int], ys: List[Int]) -> List[Int] = {
  var i = 0;
  var j = 0;
  var out: List[Int] = [];
  while i < xs.size and j < ys.size {
    if xs[i] < ys[j] { out.push(xs[i]); i = i + 1; }
    else if xs[i] > ys[j] { out.push(ys[j]); j = j + 1; }
    else { out.push(xs[i]); i = i + 1; j = j + 1; }
  }
  return out + xs.drop(i) + ys.drop(j);
}
test loses_nothing = { assert merge([1, 3], ys: [3, 4]).size == 40; }
",
    );
    let cost = tested.report.checks[0].diag.as_ref().unwrap().cost.unwrap();
    assert!(cost.dropped > 10 && cost.untried == 0 && cost.steps < 200_000, "{cost:?}");
}

/// Checks that stop for the same reason get one search, so the next reason gets one too.
#[test]
fn one_cause_is_looked_at_once() {
    let (_, tested) = program(
        "cause",
        "fn first(n: Int) -> Int = { let most = 170141183460469231731687303715884105727; return most * 9; }
fn price(n: Int) -> Int = n * 8;
test a = { assert first(7) == 7; }
test b = { assert first(8) == 8; }
test c = { assert first(9) == 9; }
test d = { assert price(10) == 90; }
",
    );
    let has = |i: usize| tested.report.checks[i].diag.as_ref().unwrap().cost.is_some();
    assert_eq!([0, 1, 2, 3].map(has), [true, false, false, true]);
}

/// An arm no run took has nothing to do with what is wrong.
#[test]
fn an_arm_nobody_took_is_left_alone() {
    let value = "match n { 0 => 10 + 20; 1 => 30 + 40; _ => n - 5; }";
    let returns = "{ match n { 0 => { return 10 + 20; } 1 => { return 30 + 40; } _ => { return n - 5; } } }";
    for body in [value, returns] {
        let (_, tested) =
            program("arms", &format!("fn f(n: Int) -> Int = {body}\ntest other = {{ assert f(7) == 100; }}\n"));
        let cost = tested.report.checks[0].diag.as_ref().unwrap().cost.unwrap();
        let tried = "the two numbers that are asked for, `+` for `-`, `6` for `5`";
        assert_eq!((cost.dropped, cost.untried), (4, 0), "{tried} in {body}");
    }
}

/// A branch that was not taken, and `<=` where nothing was ever equal: no run is needed to know that they change nothing.
#[test]
fn what_could_not_change_the_run_is_not_run() {
    let (_, tested) = program(
        "idle",
        "fn f(n: Int) -> Int = {
  if n > 90 { return n * 2 + 3; }
  while n < 0 { return n * 4; }
  return if n < 50 then n - 5 else n * 6;
}
test other = { assert f(7) == 100; }
",
    );
    let cost = tested.report.checks[0].diag.as_ref().unwrap().cost.unwrap();
    // Each comparison turned round, its number one up and one down; `n - 5` with another sign, twice, or number, twice.
    assert_eq!((cost.dropped, cost.untried), (3 + 2 + 3 + 4, 0));
}

/// An edit that breaks a short example is not tried on the long run that is red.
#[test]
fn a_short_example_refutes_before_a_long_run() {
    let long = "fn next(n: Int) -> Int = if n > 1000 then n - 1000 else n + 7;
fn far(steps: Int) -> Int = { var n = 0; for i in 0..<steps { n = next(n); } return n; }
test long = { assert far(3000) == -1; }
";
    let short = "@cases(1 -> 8, 1000 -> 1007, 1001 -> 1, 1002 -> 2)\nfn same(n: Int) -> Int = next(n);\n";
    let steps = |name: &str, text: &str| {
        let (_, tested) = program(name, text);
        let red = tested.report.checks.iter().find(|c| c.name == "m.long").unwrap();
        let cost = red.diag.as_ref().unwrap().cost.unwrap();
        (cost.steps, cost.dropped)
    };
    let ((alone, dropped), (with, dropped_with)) = (steps("long", long), steps("short", &format!("{long}{short}")));
    assert_eq!(dropped, dropped_with);
    assert!(with * 2 < alone, "{with} of {alone}");
}

/// Checks that are red for reasons of their own are looked at together, and each gets its own fix.
#[test]
fn two_mistakes_have_a_fix_each() {
    let (_, tested) = program(
        "two",
        "fn more(n: Int) -> Int = n - 1;
fn double(n: Int) -> Int = n + 2;
test a = { assert more(10) == 11; }
test b = { assert double(10) == 20; }
",
    );
    let fixes = |i: usize| does(&tested.report.checks[i].diag.as_ref().unwrap().fixes);
    assert_eq!((fixes(0), fixes(1)), (vec!["`+` for `-` in m.more"], vec!["`*` for `+` in m.double"]));
}

/// Two states name what may not be there: each law that is offered rules out a start, and both are one fix, tried.
#[test]
fn the_laws_that_a_drawn_start_lacks_are_a_fix() {
    let text = "type Book(title: Text);
state books: Map[Id[Book], Book];
state loans: Map[Int, Id[Book]];
state held: Set[Id[Book]];
rule add(book: Id[Book]) = { books[book] = Book(\"a\"); }
@guard(book in books else NoBook)
rule lend(no: Int, book: Id[Book]) = { loans[no] = book; }
@guard(book in books else NoBook)
rule hold(book: Id[Book]) = { held.insert(book); }
law all_there(t: Trace[lend | hold]) =
  t.states.all(w => w.loans.values.all(l => w.books[l].title.size >= 0) and w.held.all(b => w.books[b].title.size >= 0));
";
    let (_, tested) = program("lacks", text);
    let d = tested.report.checks[0].diag.as_ref().unwrap();
    let [fix] = &d.fixes[..] else { panic!("{d:?}") };
    assert_eq!((fix.effect, fix.checked.red), (Effect::Strengthens, 0));
    // What is a fix is no guess any more, and says still how it is known.
    assert!(d.guess().is_none(), "{d:?}");
    assert!(d.notes.iter().any(|n| n.starts_with("one more law: ") && n.contains("not proven")), "{d:?}");
    let [edit] = &fix.edits[..] else { panic!("{fix:?}") };
    assert_eq!(edit.text.matches("\nlaw ").count(), 2, "{}", edit.text);
    let (_, green) = program("lacks-none", &format!("{text}{}", edit.text));
    assert!(green.report.checks.iter().all(|c| c.status == Status::Pass), "{:?}", green.report.checks);
}

/// A law that was tried and does not mend is offered to nobody.
#[test]
fn a_law_that_does_not_mend_is_not_offered() {
    let shop = |more_rules: &str, more: &str| {
        format!(
            "type Book(title: Text);
state books: Map[Id[Book], Book];
state loans: Map[Int, Id[Book]];
@guard(book in books else NoBook)
rule lend(no: Int, book: Id[Book]) = {{ loans[no] = book; }}
{more_rules}
law all_there(t: Trace[lend]) =
  t.states.all(w => w.loans.values.all(l => w.books[l].title.size >= 0){more});
"
        )
    };
    let burn = "rule burn(book: Id[Book]) = { books.remove(book); }";
    // One is false itself. The other holds, and the red law wants more than that.
    for (name, text, says) in [
        ("lacks-false", shop(burn, ""), "tried: one more law, `loans_is_in_books`, fails itself"),
        ("lacks-more", shop("", " and w.loans.size < 2"), "`loans_is_in_books`, `all_there` still fails"),
    ] {
        let (_, tested) = program(name, &text);
        let d = tested.report.checks.iter().find_map(|c| c.diag.as_ref()).unwrap();
        assert!(d.fixes.iter().all(|f| f.effect == Effect::Unknown), "{name}: {:?}", d.fixes);
        assert!(d.notes.iter().any(|note| note.starts_with("tried: ") && note.contains(says)), "{name}: {d:?}");
        let options: Vec<(&str, usize)> = d.alternatives.iter().map(|a| (&*a.does, a.edits.len())).collect();
        let [(cannot_be, 0), (can_be, 0)] = options[..] else { panic!("{name}: {options:?}") };
        assert!(cannot_be.starts_with("this start cannot be: say what is always so of `w."), "{cannot_be}");
        assert!(can_be.starts_with("this start can be: "), "{can_be}");
    }
}

/// That a fix mends another red check too is said of all its draws: a tenth of them do not come to the one that is red.
#[test]
fn what_is_mended_too_is_asked_with_all_its_samples() {
    let (_, tested) = program(
        "too",
        "fn twice(n: Int) -> Int = n * 3;
test two = { assert twice(2) == 4; }
test rare(n: 0..=100) = { assert n != 13 or twice(n) == 0; }
",
    );
    let [two, rare] = &tested.report.checks[..] else { panic!("two checks") };
    assert_eq!((two.status, rare.status), (Status::Fail, Status::Fail));
    let d = two.diag.as_ref().unwrap();
    assert!(!d.fixes.is_empty() && d.related.is_empty(), "{d:?}");
    assert!(!rare.diag.as_ref().unwrap().notes.iter().any(|n| n.contains("mends this too")), "{rare:?}");
}

/// The law that is offered may itself need one: what is handed on was waited for, by somebody who has a name.
#[test]
fn what_an_offered_law_lacks_is_offered_with_it() {
    let (_, tested) = program(
        "lacks-two",
        "type Id = 0..=9;
state names: Map[Id, 0..=9];
state waits: Set[Id];
state holds: Set[Id];
rule join(who: Id) = { names[who] = 0; }
@guard(who in names else Unknown)
rule wait_for(who: Id) = { waits.insert(who); }
@guard(who in waits else Nobody)
rule hand_on(who: Id) = { waits.remove(who); holds.insert(who); }
law all_have_a_name(t: Trace[join | wait_for | hand_on]) = t.states.all(w => w.holds.all(who => w.names[who] <= 9));
",
    );
    let d = tested.report.checks[0].diag.as_ref().unwrap();
    let [fix] = &d.fixes[..] else { panic!("{d:?}") };
    assert!(fix.does.starts_with("with 2 more laws `all_have_a_name` is green"), "{}", fix.does);
    assert_eq!((fix.effect, fix.edits[0].text.matches("\nlaw ").count()), (Effect::Strengthens, 2));
}
