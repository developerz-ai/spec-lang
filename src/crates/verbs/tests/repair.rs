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
    repair(&project, &suite.loaded, &mut tested.report.checks, Among::All, CONFIG, &Store::Off);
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
@guard(by >= 0 else No)
rule up(by: 0..=9) = { n = n + by; }
law still(t: Trace[up]) = t.states.all(w => w.n == 0);
",
    );
    let d = tested.report.checks[0].diag.as_ref().unwrap();
    assert_eq!(does(&d.fixes), ["`*` for `+` in m.up"], "the guard is always true, and `by < 0` never");
}

/// Edits of a loop's counter make loops without an end. Each stops at the steps it may take.
#[test]
fn a_search_ends() {
    let clock = std::time::Instant::now();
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
test loses_nothing = { assert merge([1, 3], ys: [3, 4]).size == 4; }
",
    );
    let cost = tested.report.checks[0].diag.as_ref().unwrap().cost.unwrap();
    assert!(cost.dropped > 10 && cost.steps < 20_000_000, "{cost:?}");
    eprintln!("{cost:?} in {:?}", clock.elapsed());
}

/// Whoever is not told that a search ended early takes "no fix" for "there is none".
#[test]
fn what_was_not_tried_is_counted() {
    let many: String = (0..30).map(|i| format!("  if n == {i} {{ return {i} + 1; }}\n")).collect();
    let (_, tested) = program(
        "untried",
        &format!("fn f(n: Int) -> Int = {{\n{many}  return n;\n}}\ntest last = {{ assert f(100) == 101; }}\n"),
    );
    let d = tested.report.checks[0].diag.as_ref().unwrap();
    let cost = d.cost.unwrap();
    assert!(cost.dropped as usize + d.fixes.len() <= 64 && cost.untried > 20, "{cost:?}");
}

/// The 64 edits that are tried are those of what ran last, where a wrong value is made as a rule.
#[test]
fn what_ran_last_is_tried_first() {
    let many: String = (0..30).map(|i| format!("  if n == {i} {{ return {i} + 1; }}\n")).collect();
    let (_, tested) = program(
        "order",
        &format!(
            "fn before(n: Int) -> Int = {{\n{many}  return n;\n}}
fn after(n: Int) -> Int = n - 1;
test both = {{ let n = before(100); assert after(n) == 101; }}
"
        ),
    );
    let d = tested.report.checks[0].diag.as_ref().unwrap();
    assert_eq!(does(&d.fixes), ["`+` for `-` in m.after"]);
}

/// Checks that stop for the same reason get one search, so the next reason gets one too.
#[test]
fn one_cause_is_looked_at_once() {
    let (_, tested) = program(
        "cause",
        "fn first(xs: List[Int]) -> Int = xs[1];
fn price(n: Int) -> Int = n * 8;
test a = { assert first([7]) == 7; }
test b = { assert first([8]) == 8; }
test c = { assert first([9]) == 9; }
test d = { assert price(10) == 90; }
",
    );
    let has = |i: usize| tested.report.checks[i].diag.as_ref().unwrap().cost.is_some();
    assert_eq!([0, 1, 2, 3].map(has), [true, false, false, true]);
}

/// An arm no run took has nothing to do with what is wrong.
#[test]
fn an_arm_nobody_took_is_left_alone() {
    let (_, tested) = program(
        "arms",
        "fn f(n: Int) -> Int = match n { 0 => 10 + 20; 1 => 30 + 40; _ => n - 5; }
test other = { assert f(7) == 100; }
",
    );
    let cost = tested.report.checks[0].diag.as_ref().unwrap().cost.unwrap();
    assert_eq!((cost.dropped, cost.untried), (4, 0), "the two numbers that are asked for, `+` for `-`, `6` for `5`");
}
