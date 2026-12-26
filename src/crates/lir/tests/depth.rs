//! Whatever a recursion goes through, both evaluators end it with `E-RUNTIME` on the stack they run on, and the
//! checks after it still run.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_diag::{Diag, Limit};
use spec_lang_ir::load_sources;
use spec_lang_lir::{eval, lower};
use spec_lang_testing::{Config, run_all};
use spec_lang_types::Checked;

const PROGRAM: &str = "
type Even = Int where even(self);
state last: Int = 0;

fn by_if(n: Int) -> Int = if n < 0 then 0 else by_if(n + 1) + 1;
fn by_match(o: Option[Int]) -> Int = match o { Some(n) => { return by_match(Some(n + 1)) + 1; } none => 0; }
fn by_lambda(n: Int) -> Int = [n].map(x => by_lambda(x + 1)).fold(0, (a, b) => a + b);
fn by_block(n: Int) -> Int = { if n >= 0 { for i in [n] { while true { return by_block(i + 1) + 1; } } } return 0; }
fn by_else(n: Int) -> Int = (if by_else(n + 1) > 0 then 1 else fail Low) else 2;
fn by_text(n: Int) -> Text = \"{by_text(n + 1)}{n}\";
fn even(n: Int) -> Bool = n == 0 or half(n - 2) == 0;
fn half(n: Even) -> Int = n;
rule by_rule(k: Int) -> () = { last = k; by_rule(k + 1); }

test if_ = { assert by_if(0) == 0; }
test match_ = { assert by_match(Some(0)) == 0; }
test lambda = { assert by_lambda(0) == 0; }
test block = { assert by_block(0) == 0; }
test else_ = { assert by_else(0) == 0; }
test text = { assert by_text(0) == \"\"; }
test claim = { assert half(1_000_001) == 0; }
test rule_ = { by_rule(0); }
test drawn(n: 0..=9) = { assert by_if(n) == 0; }
law traced(t: Trace[by_rule]) = t.steps.size == 0;
test the_last_check_still_runs = { assert by_if(-1) == 0; }
";

#[test]
fn every_recursion_ends_as_a_failed_check() {
    let sources = vec![("m".into(), "m.slg".into(), PROGRAM.into())];
    let program = Checked::typed(load_sources(sources).unwrap_or_else(|f| panic!("{}", f.render()))).unwrap();
    let cfg = Config { runs: 16, traces: 16, jobs: 8, ..Config::default() };
    let too_deep =
        |d: &Diag| d.code == "E-RUNTIME" && d.limit == Some(Limit::Depth) && d.message.contains("nested 30000 deep");

    let report = run_all(&program, cfg);
    let (last, deep) = report.checks.split_last().unwrap();
    assert!(last.diag.is_none());
    for c in deep {
        let d = c.diag.as_ref().unwrap_or_else(|| panic!("{} passed", c.decl));
        assert!(too_deep(d), "{}: {}: {}", c.decl, d.code, d.message);
    }

    let lir = lower(&program).unwrap_or_else(|ds| panic!("{ds:?}"));
    let outcomes = eval::run_all(&lir, cfg);
    let (last, deep) = outcomes.split_last().unwrap();
    assert!(last.diag.is_none());
    for c in deep {
        let d = c.diag.as_ref().unwrap_or_else(|| panic!("{} passed", c.name));
        assert!(too_deep(d), "{}: {}: {}", c.name, d.code, d.message);
    }
}

/// Each step asks of the value it makes only what is new in it: neither the steps nor the depth of a check run out.
#[test]
fn a_value_that_grows_by_one_record_a_step_costs_one_record_a_step() {
    let program = "
        type Chain = End | Link(rest: Chain, n: Int where self >= 0);
        fn grown(n: Int) -> Chain = { var c: Chain = End; for i in 0..<n { c = Link(c, n: i); } return c; }
        fn top(c: Chain) -> Int = match c { End => -1; Link(_, n) => n; }
        test a_long_one = { assert top(grown(5000)) == 4999; }
        test a_wrong_one = { let c = Link(Link(grown(50), n: 3), n: -1); }
    ";
    let program = Checked::typed(load_sources(vec![("m".into(), "m.slg".into(), program.into())]).unwrap()).unwrap();
    let engine: Vec<_> = run_all(&program, Config::default()).checks.into_iter().map(|c| c.diag).collect();
    let lir: Vec<_> = eval::run_all(&lower(&program).unwrap(), Config::default()).into_iter().map(|c| c.diag).collect();
    for ends in [engine, lir] {
        assert_eq!(
            ends.iter().map(|d| d.as_ref().map(|d| d.code)).collect::<Vec<_>>(),
            [None, Some("E-CLAIM")],
            "{ends:?}"
        );
    }
}

/// A value that is made of two of itself is twice as large each time, also where it only points at the same one twice:
/// it ends with `E-RUNTIME`, long before the steps, the memory or whoever waits for its text do.
#[test]
fn a_value_that_doubles_ends_before_the_memory_does() {
    let program = r#"
        type Tree = Leaf | Two(a: Tree, b: Tree);
        fn doubled(n: Int) -> Text = { var s = "ab"; for i in 0..<n { s = "{s}{s}"; } return s; }
        fn quoted(n: Int) -> List[Text] = { var s = ["\""]; for i in 0..<n { s = ["{s}"]; } return s; }
        fn joined(n: Int) -> List[Int] = { var xs = [1]; for i in 0..<n { xs = xs + xs; } return xs; }
        fn shared(n: Int) -> Tree = { var t: Tree = Leaf; for i in 0..<n { t = Two(t, b: t); } return t; }
        type Held[T] = None_ | Both(a: Held[T], b: Held[T], of: T);
        fn held(n: Int) -> Held[Int] = { var t: Held[Int] = None_; for i in 0..<n { t = Both(t, b: t, of: i); } return t; }
        fn squared(n: Int) -> Int = { var xs = [1, 2, 3, 4]; for i in 0..<n { xs = xs.flat_map(x => xs); } return xs.size; }
        fn filled(n: Int) -> Int = { var s = "aaaa"; for i in 0..<n { s = s.replace("a", new: s); } return s.size; }
        fn between(n: Int) -> Int = { var s = "a"; for i in 0..<n { s = [s, s, s, s].join(s); } return s.size; }
        test a_list_of_lists = { assert squared(5) > 0; }
        test a_text_in_itself = { assert filled(6) > 0; }
        test texts_between_texts = { assert between(30) > 0; }
        test a_text = { assert doubled(60).size > 0; }
        test a_text_in_quotes = { assert quoted(60).size > 0; }
        test a_list = { assert joined(60).size > 0; }
        test a_tree_of_one_twice = { let t = shared(60); assert t.is(Two(_, _)); }
        test a_tree_with_types = { let t = held(60); assert t.is(Both(_, _)); }
        test some_steps = {
            assert squared(2) == 256 and filled(2) == 256 and between(3) == 343;
            assert doubled(10).size == 2048 and joined(10).size == 1024;
            let t = shared(2);
            assert shared(12) == shared(12);
            assert quoted(1) == ["[\"\\\"\"]"] and "{t}" == "Two(Two(Leaf, b: Leaf), b: Two(Leaf, b: Leaf))";
        }
    "#;
    let program = Checked::typed(load_sources(vec![("m".into(), "m.slg".into(), program.into())]).unwrap()).unwrap();
    let engine: Vec<_> = run_all(&program, Config::default()).checks.into_iter().map(|c| c.diag).collect();
    let lir: Vec<_> = eval::run_all(&lower(&program).unwrap(), Config::default()).into_iter().map(|c| c.diag).collect();
    for ends in [engine, lir] {
        let codes = ends.iter().map(|d| d.as_ref().map(|d| d.code)).collect::<Vec<_>>();
        let stopped = Some("E-RUNTIME");
        assert_eq!(codes, [stopped, stopped, stopped, stopped, stopped, stopped, stopped, stopped, None], "{ends:?}");
    }
}
