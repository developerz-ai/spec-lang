//! Bodies that are found for holes, each program with what a reader would write there.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_check::check;
use spec_lang_diag::Diag;
use spec_lang_fill::{Budget, Ended, Found, Scratch, Taken, holes, search};
use spec_lang_ir::load_sources;
use spec_lang_testing::Config;
use spec_lang_types::Checked;
use spec_lang_world::stack::with_stack;

fn load(text: &str) -> Result<Checked, Vec<Diag>> {
    let program = load_sources(vec![("m".into(), "m.slg".into(), text.into())]).map_err(|f| f.errors)?;
    check(program).map_err(|f| f.errors)
}

fn fill(text: &str, steps: u64) -> Found {
    let program = load(text).unwrap_or_else(|e| panic!("{e:#?}"));
    let hole = holes(&program).into_iter().next().expect("a hole");
    let mut scratch = Scratch::of(&program, &hole).expect("a type somebody can write");
    for _ in 0..5 {
        match load(&format!("{text}{}", scratch.text())) {
            Ok(program) => {
                let budget = Budget { steps, bodies: 5 };
                let look = || search(&program, &scratch, Config::default(), budget, &|| false, &mut |_| Taken::New);
                return with_stack(look).expect("the hole");
            }
            Err(errors) => {
                if std::env::var_os("FILL_SAYS").is_some() {
                    for e in &errors {
                        let at = e.span.map(|s| s.lo as usize).unwrap_or(0);
                        let all = format!("{text}{}", scratch.text());
                        let line = all[..at].rfind('\n').map_or(0, |i| i + 1);
                        eprintln!("{}: {} | {}", e.code, e.message, all[line..].lines().next().unwrap_or(""));
                    }
                }
                scratch.without(&errors).unwrap_or_else(|why| panic!("{why}: {errors:#?}"));
            }
        }
    }
    panic!("the operations do not settle");
}

fn texts(found: &Found) -> Vec<&str> {
    found.bodies.iter().map(|b| b.text.as_str()).collect()
}

const STEPS: u64 = 20_000_000;

/// The body `wanted` comes first.
#[track_caller]
fn finds(text: &str, wanted: &str) {
    let found = fill(text, STEPS);
    if std::env::var_os("FILL_SAYS").is_some() {
        eprintln!("{found:#?}");
    }
    assert_eq!(texts(&found).first(), Some(&wanted), "{found:#?}");
}

#[test]
fn arithmetic_from_three_cases() {
    finds("@cases((2, 3) -> 7, (5, 1) -> 6, (0, 4) -> 1)\nfn f(a: Int, b: Int) -> Int = ?f;\n", "a * b + 1");
}

#[test]
fn a_condition_over_a_sum() {
    let text = "type Seat = Free | Held(by: Id[User], until: Time) | Sold(to: Id[User]);\n\
        const ana: Id[User] = Id(1);\n\
        @cases((Free, 5s) -> true, (Held(ana, 10min), 9min) -> false, (Held(ana, 10min), 10min) -> true,\n\
          (Held(ana, 10min), 11min) -> true, (Sold(ana), 5s) -> false)\n\
        fn open(s: Seat, t: Time) -> Bool = ?open;\n";
    finds(text, "match s { Free => true; Held(_, until) => until <= t; Sold(_) => false; }");
}

#[test]
fn one_thing_or_the_other() {
    let text = "@cases((3, true) -> 3, (3, false) -> 0, (9, true) -> 9, (9, false) -> 0)\n\
        fn paid(n: Int, on: Bool) -> Int = ?paid;\n";
    finds(text, "if on then n else 0");
}

#[test]
fn a_sum_over_what_a_function_picks() {
    let text = "type Line(sku: Text, qty: Int, price: Int);\n\
        @cases(([]) -> 0, ([Line(\"a\", qty: 2, price: 5)]) -> 10,\n\
          ([Line(\"a\", qty: 2, price: 5), Line(\"b\", qty: 1, price: 7)]) -> 17)\n\
        fn total(lines: List[Line]) -> Int = ?total;\n";
    finds(text, "lines.sum(it.price * it.qty)");
}

/// Each field is a search of its own: together they would be out of reach.
#[test]
fn a_record_from_its_fields() {
    let text = "type Vec3(x: Int, y: Int, z: Int);\n\
        @cases((Vec3(1, y: 2, z: 3), Vec3(10, y: 20, z: 30)) -> Vec3(11, y: 22, z: 33),\n\
          (Vec3(0, y: 5, z: -1), Vec3(4, y: 0, z: 9)) -> Vec3(4, y: 5, z: 8))\n\
        fn plus(a: Vec3, b: Vec3) -> Vec3 = ?plus;\n";
    finds(text, "Vec3(a.x + b.x, y: a.y + b.y, z: a.z + b.z)");
}

/// What is left of the sum without one of its terms is looked up.
#[test]
fn a_sum_with_a_heavy_term() {
    let text = "@cases((1, 2, 3, 4) -> 14, (2, 5, 7, 1) -> 17, (0, 9, 3, 3) -> 9, (4, 4, 0, 5) -> 16, (3, 1, 2, 2) -> 7)\n\
        fn f(a: Int, b: Int, c: Int, d: Int) -> Int = ?f;\n";
    finds(text, "a * b + c * d");
}

/// A refusal says of a guard that it did not hold, or with the error of a later one that it did.
#[test]
fn a_guard_from_what_was_refused() {
    let text = "state left: Int = 3;\n\
        state open: Bool = true;\n\
        @guard(?open_enough else Closed)\n@guard(n <= left else Empty)\n\
        rule take(n: 1..=9) = { left = left - n; }\n\
        rule close() = { open = false; }\n\
        test empty = { take(4) -> fail Empty; }\n\
        test shut = { close(); take(1) -> fail Closed; }\n";
    finds(text, "open");
}

/// A step that an earlier clause refuses never comes to the hole, so it says nothing of what stands there.
#[test]
fn a_step_that_is_refused_before_the_hole() {
    let text = "state left: Int = 3;\n\
        @guard(n > 0 else NotPositive)\n@guard(?enough else Short)\n\
        rule take(n: Int) = { left = left - n; }\n\
        test short = { take(0) -> fail NotPositive; take(4) -> fail Short; }\n\
        test none = { take(-1) -> fail NotPositive; take(3); take(1) -> fail Short; }\n\
        test some = { take(2); left -> 1; }\n";
    finds(text, "n <= left");
}

/// Each step of a test is an example, in the world that the steps before it have left: in the first one every guard over
/// an empty set is the same as `true`.
#[test]
fn a_guard_over_what_a_test_has_done() {
    let text = "state over: Set[Int];\n\
        @guard(?free else Ended)\nrule put(tx: Int) = { over = over + Set(tx); }\n\
        test one = { put(1); put(1) -> fail Ended; put(2); }\n\
        @given(one)\ntest two = { put(2) -> fail Ended; put(0); put(3); put(1) -> fail Ended; put(0) -> fail Ended; }\n";
    finds(text, "not over.contains(tx)");
}

/// At the first call `9` is as good as the sum. It brings the run to a second one, and there they differ.
#[test]
fn a_write_that_a_later_step_tells_apart() {
    let text = "state left: Int = 5;\n\
        rule give(n: 1..=9) = { left = ?next; }\n\
        test back = { give(4); left -> 9; give(1); left -> 10; }\n";
    finds(text, "n + left");
}

/// A constant is worked out when the program is checked, and this one needs the hole.
#[test]
fn a_constant_that_waits_for_the_hole() {
    let text = "const last: Int = at(7, rank: 7);\n\
        state here: Int = at(1, rank: 0);\n\
        @cases((0, 0) -> 0, (3, 1) -> 11, (7, 2) -> 23)\n\
        fn at(file: Int, rank: Int) -> Int = ?at;\n\
        fn squares() -> Int = 8 * 8;\n\
        test the_corner = { assert last == 63; assert here == 1; }\n";
    finds(text, "file + rank * 8");
}

/// A test that comes to the hole says nothing of what it has to give there, and is asked of what the rows leave.
#[test]
fn a_row_and_a_test_far_away() {
    let text = "@cases((3) -> 6)\nfn twice(n: Int) -> Int = ?twice;\n\
        fn four(n: Int) -> Int = twice(twice(n));\n\
        test far = { assert four(5) == 20; }\n";
    finds(text, "n + n");
}

/// What is out of reach ends with the budget, and not much later.
#[test]
fn the_budget_is_the_end() {
    let text = "@cases((1) -> 17, (2) -> 3, (3) -> 99, (4) -> 5, (5) -> 1234, (6) -> 8)\nfn f(n: Int) -> Int = ?f;\n";
    let found = fill(text, 300_000);
    assert!(found.steps < 400_000, "{}", found.steps);
}

/// Of a type with three values somebody has soon seen every body there is.
#[test]
fn a_search_ends_when_there_is_nothing_else() {
    let text = "type Light = Red | Green | Amber;\n\
        @cases(Red -> Green, Green -> Amber, Amber -> Red)\n\
        fn next(l: Light) -> Light = ?next;\n";
    finds(text, "match l { Red => Green; Green => Amber; Amber => Red; }");
    assert_eq!(fill(text, STEPS).ended, Ended::Closed);
}

/// A check whose run is longer than the search allows says nothing against a body.
#[test]
fn a_long_run_is_no_reason_against_a_body() {
    let text = "@cases((3) -> 6, (4) -> 8)\nfn twice(n: Int) -> Int = ?twice;\n\
        test long = { assert (1..=200000).fold(0, (sum, n) => sum + n) > twice(1); }\n";
    finds(text, "n + n");
}

/// Where the text of a value stands in every row, the value may stand.
#[test]
fn a_text_from_the_values_it_shows() {
    let text = "type Vec3(x: Int, y: Int, z: Int);\n\
        @cases(Vec3(1, y: -2, z: 3) -> \"1,-2,3\", Vec3(0, y: 40, z: 7) -> \"0,40,7\")\n\
        fn text_of(v: Vec3) -> Text = ?text_of;\n";
    finds(text, "\"{v.x},{v.y},{v.z}\"");
    let told = "@cases((\"Ana\", 1) -> \"Ana: 1 cup\", (\"Bob\", 3) -> \"Bob: 3 cups\", (\"Eva\", 12) -> \"Eva: 12 cups\")\n\
        fn told(who: Text, n: Int) -> Text = ?told;\n";
    finds(told, "if n <= 1 then \"{who}: {n} cup\" else \"{who}: {n} cups\"");
}
