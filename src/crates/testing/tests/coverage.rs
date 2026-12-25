//! Which ways no check went: every kind of way is said when it is missing, and not said when a check goes it.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_ir::load_sources;
use spec_lang_testing::{Config, Status, checks, covered};
use spec_lang_types::Checked;

/// `what text: missing nearest`, a line each, and what only drawn values refused.
fn missing(text: &str, jobs: usize) -> (Vec<String>, Vec<String>) {
    let p = load_sources(vec![("m".into(), "m.slg".into(), text.into())]).unwrap_or_else(|e| panic!("{}", e.render()));
    let p = Checked::typed(p).unwrap();
    let config = Config { runs: 40, traces: 10, jobs, ..Config::default() };
    let (report, coverage) = covered(&p, &checks(&p.prog), config);
    assert!(report.green(), "{}", report.checks.iter().filter_map(|c| c.diag.as_ref()).count());
    let line = |u: &spec_lang_testing::Uncovered| {
        let near = u.nearest.map(|n| format!(" {n}")).unwrap_or_default();
        format!("{} {}: {}{near}", u.what.as_str(), p.prog.snippet(u.at), u.missing)
    };
    (coverage.uncovered.iter().map(line).collect(), coverage.derived_only)
}

const TANK: &str = "state level: Int = 0;
fn grade(n: Int) -> Text = match n { 0 => \"empty\"; 1 => \"low\"; _ => \"some\"; }
fn last_digit(n: Int) -> Int = { var k = n; while k > 9 { k = k - 10; } if k == 3 { return 0; } return k; }
fn forgotten(n: Int) -> Int = if n > 0 then ?later else n;
@guard(by > 0 else Nothing, level + by <= 30 else Full)
rule fill(by: 0..=40) = { level = level + by; }
rule drain() = { level = 0; }
";

#[test]
fn every_way_that_is_missing() {
    let tests = "test first = { fill(10); assert grade(level) == \"some\"; assert grade(0) == \"empty\"; }
test cut = { assert last_digit(8) == 8; }
";
    let (missing, derived) = missing(&format!("{TANK}{tests}"), 1);
    assert_eq!(
        missing,
        [
            "arm 1 => \"low\";: taken",
            "while k > 9: true",
            "if k == 3: true",
            "body forgotten: run",
            "guard by > 0: refused",
            "edge by > 0: last that holds 9",
            "guard level + by <= 30: refused",
            "edge level + by <= 30: last that holds 20",
            "body drain: run",
        ]
    );
    assert!(derived.is_empty());
}

#[test]
fn the_arms_of_a_match_that_returns() {
    let text = "fn sign(n: Int) -> Int = {
  match n {
    0 => { return 0; }
    1 => { return 1; }
    _ => { }
  }
  return 9;
}
test some = { assert sign(0) == 0 and sign(5) == 9; }
";
    assert_eq!(missing(text, 1).0, ["arm 1 => { return 1; }: taken"]);
}

#[test]
fn a_way_a_check_goes_is_not_missing() {
    let tests = "test low = { assert grade(1) == \"low\"; assert grade(0) == \"empty\"; assert grade(2) == \"some\"; }
test cut = { assert last_digit(45) == 5; assert last_digit(3) == 0; }
test ends = { assert forgotten(0) == 0; drain(); fill(1); fill(0) -> fail Nothing; fill(29); fill(1) -> fail Full; }
";
    let (missing, derived) = missing(&format!("{TANK}{tests}"), 1);
    assert_eq!(missing, ["if n > 0: true"], "what stands behind it is a hole");
    assert!(derived.is_empty());
}

/// A law has choices too: an arm no trace met is one of whose value nobody asked.
#[test]
fn the_arms_of_a_law() {
    let law = "law replies(t: Trace[drain]) = t.steps.all(s => { return match s.reply { Ok(_) => true; Err(_) => false; } });
test all = { forgotten(0); last_digit(3); last_digit(12); assert grade(0) != grade(1) and grade(2) == \"some\"; fill(1); }
";
    let (missing, _) = missing(&format!("{TANK}{law}"), 1);
    let of_law: Vec<_> = missing.iter().filter(|m| m.contains("Err")).collect();
    assert_eq!(of_law, ["arm Err(_) => false;: taken"], "{missing:?}");
}

/// A law over values is one body more.
#[test]
fn the_ways_of_a_law_over_values() {
    let law = "law graded(n: 0..=9) = if n > 9 then grade(n) == \"low\" else grade(n) != \"\";\n";
    let (missing, _) = missing(&format!("{TANK}{law}"), 1);
    let of_law: Vec<_> = missing.iter().filter(|m| m.contains("n > 9")).collect();
    assert_eq!(of_law, ["if n > 9: true"], "{missing:?}");
}

/// A drawn value goes a way like any other. That it does is no example.
#[test]
fn what_only_drawn_values_refuse() {
    let law = "test low = { fill(1); }\nlaw full(t: Trace[fill | drain]) = t.states.all(w => w.level <= 30);\n";
    let text = format!(
        "{}{law}",
        TANK.lines().skip(4).fold(TANK.lines().take(1).collect::<String>() + "\n", |t, l| t + l + "\n")
    );
    let (missing_one, derived) = missing(&text, 1);
    assert_eq!(derived, ["m.fill.Nothing", "m.fill.Full"]);
    assert!(!missing_one.iter().any(|m| m.starts_with("guard")), "{missing_one:?}");
    assert_eq!(missing(&text, 4), (missing_one, derived), "the threads do not matter");
}

/// What stands behind a guard that let nobody through is not said beside the guard.
#[test]
fn a_shut_guard_says_it_for_the_body() {
    let text = "state open: Bool = false;
@guard(open else Shut)
rule enter() = { if open { open = false; } }
test shut = { enter() -> fail Shut; }
";
    assert_eq!(missing(text, 1).0, ["guard open: accepted"]);
}

/// Of a law that is not asked nothing is missing, and one premise that nothing meets hides those behind it.
#[test]
fn laws_that_say_nothing() {
    let laws =
        "law replies(t: Trace[drain]) = t.steps.all(s => { return match s.reply { Ok(_) => true; Err(_) => false; } });
law deep(t: Trace[drain]) = t.states.all(w => w.level > 30 implies (w.level > 31 implies w.level > 32));
";
    let p = load_sources(vec![("m".into(), "m.slg".into(), format!("{TANK}{laws}"))]).unwrap();
    let p = Checked::typed(p).unwrap();
    let all = checks(&p.prog);
    let (_, coverage) = covered(&p, &all[1..], Config { reached_only: true, ..Config::default() });
    let of_a_law = |u: &spec_lang_testing::Uncovered| matches!(u.decl, spec_lang_ir::DeclRef::Law(_));
    assert!(!coverage.uncovered.iter().any(of_a_law), "{:?}", coverage.uncovered);
    let (report, coverage) = covered(&p, &all, Config { reached_only: true, ..Config::default() });
    assert!(coverage.uncovered.iter().any(of_a_law), "{:?}", coverage.uncovered);
    assert_eq!(report.checks[1].unmet, [0], "the second premise stands behind the first");
}

/// Every run breaks it and takes long, so other threads begin some that one thread would not have made. Where these go the
/// other way it is no part of the check. Nothing is made smaller, for that goes both ways by itself.
#[test]
fn a_red_check_came_to_what_it_would_have_on_one_thread() {
    let text = "fn slow(n: Int) -> Int = { var x = n; for i in 0..<20000 { x = (x * 31 + i) mod 1009; } return x; }
fn far(n: Int) -> Int = if n > 500 then slow(n) else slow(n + 1);
test wrong(n: 0..=1000) = { assert far(n) > 1009; }
";
    let p = load_sources(vec![("m".into(), "m.slg".into(), text.into())]).unwrap();
    let p = Checked::typed(p).unwrap();
    let on = |jobs| {
        let config = Config { runs: 40, jobs, verdict_only: true, ..Config::default() };
        let (report, coverage) = covered(&p, &checks(&p.prog)[..1], config);
        assert!(report.checks.iter().all(|c| c.status == Status::Fail));
        coverage.uncovered.iter().map(|u| (u.at, u.missing)).collect::<Vec<_>>()
    };
    let alone = on(1);
    for jobs in [2, 8] {
        assert_eq!(on(jobs), alone, "{jobs} threads");
    }
    assert_eq!(alone.len(), 1, "{alone:?}");
}
