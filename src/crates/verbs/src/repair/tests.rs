//! A search that may take less than it would need.

use super::*;
use crate::Overlay;
use spec_lang_diag::contract::Cost;
use spec_lang_testing::Runner;
use spec_lang_wire::Scratch;

/// What a search comes to: the fixes of each red check, what it cost, and the steps of the first of them alone.
struct Told {
    fixes: Vec<String>,
    cost: Cost,
    alone: u64,
}

/// What mends the red checks of a program, after so many edits at the most.
fn search(name: &str, program: &str, edits: u64) -> Told {
    let dir = Scratch::new(&format!("search-{name}")).unwrap();
    std::fs::write(dir.join("m.slg"), program).unwrap();
    let project = Project::open(&dir).unwrap();
    let loaded = project.check(&Overlay::new()).unwrap_or_else(|e| panic!("{:?}", e.errors()));
    drop(dir);
    let trial = Trial::of(&project, &loaded, Config::default(), &Store::Off);
    let p = &loaded.program.prog;
    let mut runner = Runner::allowed(&loaded.program, trial.config, ALLOWED);
    let red = checks(p).into_iter().map(|c| (c, runner.check(c).check)).filter(|(_, c)| is_red(c)).collect::<Vec<_>>();
    let names: Vec<String> = red.iter().map(|(_, c)| c.name.clone()).collect();
    let red_before = names.iter().map(String::as_str).collect();
    let reds = red.iter().map(|(c, result)| Red::of(&trial, *c, result.case.as_ref())).collect();
    let search = Search::of(&trial, reds, &red_before);
    let Searched { fixes, cost, .. } = search.run(Among::All, edits * trial.loading, 2, &|| false);
    let alone = search.reds[0].steps;
    Told { fixes: fixes.into_iter().flatten().map(|f| f.fix.does).collect(), cost, alone }
}

/// Thirty places with a number each, and what comes after them.
fn long(rest: &str) -> String {
    let many: String = (0..30).map(|i| format!("  x = x + {i};\n")).collect();
    format!("fn first(n: Int) -> Int = {{\n  var x = n;\n{many}  return x;\n}}\n{rest}")
}

/// Whoever is not told that a search ended early takes "no fix" for "there is none".
#[test]
fn what_was_not_tried_is_counted() {
    let program = long("test last = { assert first(0) == 1000; }\n");
    let Told { fixes, cost: all, .. } = search("all", &program, 1000);
    assert_eq!((fixes.len(), all.untried), (0, 0), "{all:?}");
    let few = search("few", &program, 16).cost;
    assert!((9..=16).contains(&few.dropped), "{few:?}");
    assert_eq!(few.dropped + few.untried, all.dropped);
}

/// What is wrong at the end of a run is made near it as a rule.
#[test]
fn what_ran_last_is_tried_first() {
    let after = "fn after(n: Int) -> Int = n - 1;\ntest last = { let n = first(0); assert after(n) == 436; }\n";
    let Told { fixes, cost, .. } = search("order", &long(after), 8);
    assert_eq!(fixes, ["`+` for `-` in m.after"]);
    assert!(cost.untried > 60, "{cost:?}");
}

/// What mends a check is told although the search has come to its end, and held against the others for that.
#[test]
fn a_mend_that_is_found_is_held_beyond_the_end() {
    let after = "fn after(n: Int) -> Int = n - 1;\ntest last = { let n = first(0); assert after(n) == 436; }\n";
    // One lot of eight is tried with either: with five the first mend may take what ten would, with three what six would.
    let Told { fixes, .. } = search("beyond", &long(after), 5);
    assert_eq!(fixes, ["`+` for `-` in m.after"]);
    let Told { fixes, cost, .. } = search("far-beyond", &long(after), 3);
    assert_eq!((fixes.len(), cost.dropped), (0, 7), "what was not held is counted with those not tried: {cost:?}");
}

/// Of the many traces of a law the one that broke it is asked first.
#[test]
fn the_case_that_was_found_is_tried_first() {
    let program = "state value: Int = 0;
state other: Int = 0;
rule set(n: 0..=2000) = { value = n; other = other + 5 * 2 - 3; }
law last(t: Trace[set]) = t.states.all(w => w.value != 33);
";
    let Told { cost, alone, .. } = search("case", program, 1000);
    assert!(cost.dropped >= 6 && cost.steps / u64::from(cost.dropped) < alone / 3, "{cost:?} of {alone}");
}

/// A weak check passes with nearly any edit. Those that break something else do not end the search.
#[test]
fn edits_that_break_something_do_not_end_the_search() {
    let rest = "fn before(n: Int) -> Int = n - 1;
test last = { assert first(before(1)) != 435; }
test sums = { assert first(0) == 435; }
";
    let Told { fixes, cost, .. } = search("weak", &long(rest), 1000);
    assert!(
        cost.dropped > 60 && fixes.iter().all(|f| f.ends_with("in m.before")) && fixes.len() == 3,
        "{fixes:?} {cost:?}"
    );
}

/// One mistake is where all the red checks came to, however much one of them does after it.
#[test]
fn what_every_red_check_ran_is_tried_first() {
    let rest = "fn before(n: Int) -> Int = n - 1;
fn double(n: Int) -> Int = n * 2;
test last = { assert first(before(1)) == 437; }
test also = { assert double(before(1)) == 4; }
";
    let Told { fixes, .. } = search("shared", &long(rest), 8);
    assert_eq!(fixes, ["`+` for `-` in m.before"; 2]);
}

/// Once there is a fix, others are worth as much again and no more.
#[test]
fn a_fix_ends_the_search_soon() {
    let after = "fn after(n: Int) -> Int = n - 1;\ntest last = { let n = first(0); assert after(n) == 436; }\n";
    let Told { fixes, cost, .. } = search("soon", &long(after), 1000);
    assert_eq!(fixes, ["`+` for `-` in m.after"]);
    assert!(cost.dropped < 30 && cost.untried > 60, "{cost:?}");
}

/// A run that a limit has ended comes to it with nearly every edit too: nobody waits for as many of them.
#[test]
fn nothing_is_tried_where_a_limit_ended_the_run() {
    let dir = Scratch::new("search-limit").unwrap();
    let program =
        "fn down(n: Int) -> Int = if n == 0 then 0 else down(n + 1) + 1;\ntest ends = { assert down(1) == 1; }\n";
    std::fs::write(dir.join("m.slg"), program).unwrap();
    let project = Project::open(&dir).unwrap();
    let loaded = project.check(&Overlay::new()).unwrap_or_else(|e| panic!("{:?}", e.errors()));
    let mut runner = Runner::allowed(&loaded.program, Config::default(), ALLOWED);
    let mut results = vec![runner.check(checks(&loaded.program.prog)[0]).check];
    let before = results[0].diag.clone().unwrap();
    assert!(before.limit.is_some(), "{before:?}");
    repair(&project, &loaded, &mut results, Among::All, Config::default(), &Store::Off, &|| false);
    assert_eq!(results[0].diag, Some(before));
}
