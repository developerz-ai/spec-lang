//! A place that a call changes: the LIR has the value in, and what the rule leaves out.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_lir::eval::{Config, run_all};
use spec_lang_lir::node::{Expr, ExprKind, PlaceRoot, Stmt, StmtKind};
use spec_lang_lir::{DTy, LTy, Lir, Rule, lower, walk};
use spec_lang_types::Checked;

fn program(src: &str) -> Checked {
    let loaded = spec_lang_ir::load_sources(vec![("m".into(), "m.slg".into(), src.into())]);
    Checked::typed(loaded.unwrap_or_else(|f| panic!("{}", f.render()))).unwrap()
}

fn lir(src: &str) -> Lir {
    lower(&program(src)).unwrap_or_else(|ds| panic!("{ds:?}"))
}

fn rule<'l>(l: &'l Lir, name: &str) -> &'l Rule {
    l.rules.iter().find(|r| r.info.name == name).unwrap()
}

/// The statements of the body of the rule `name`.
fn body<'l>(l: &'l Lir, name: &str) -> &'l [Stmt] {
    let ExprKind::Block(b) = &rule(l, name).body.expr().unwrap().kind else { panic!("{name} is no block") };
    &b.stmts
}

/// Each check that did not pass, with its code.
fn red(l: &Lir) -> Vec<(String, &'static str)> {
    let ended = run_all(l, Config { jobs: 1, ..Config::default() });
    ended.into_iter().filter_map(|c| Some((c.name, c.diag?.code))).collect()
}

const ADD: &str = "rule add(n: mut Int, by: Int) = { n = n + by; }\n";

#[test]
fn a_rule_gives_its_reply_and_what_it_leaves() {
    let l = lir("type Few = 0..=9;
        rule add(n: mut Few, by: Int) = { n = n + by; }
        rule next(n: mut Few) -> Int = { n = n + 1; return n * 2; }
        rule swap(a: mut Few, b: mut Int) = { let was = a; a = b; b = was; }");
    let few = || DTy::Named(named(&l, "Few"));
    assert_eq!((&rule(&l, "add").result, &rule(&l, "add").result_check), (&LTy::Int, &Some(few())));
    let two = LTy::Tuple(vec![LTy::Int, LTy::Int]);
    assert_eq!(rule(&l, "next").result, two);
    assert_eq!(rule(&l, "next").result_check, Some(DTy::Tuple(vec![DTy::Int, few()])));
    assert_eq!(rule(&l, "swap").result, two);
    assert_eq!(rule(&l, "swap").result_check, Some(DTy::Tuple(vec![few(), DTy::Int])));
}

fn named(l: &Lir, name: &str) -> spec_lang_ir::TypeId {
    let i = l.types.iter().position(|t| t.info.name == name).unwrap();
    spec_lang_ir::TypeId(u32::try_from(i).unwrap())
}

#[test]
fn a_call_that_changes_a_place_writes_it() {
    let l = lir(&format!("state counts: List[Int] = [0, 0];\n{ADD}rule count() = {{ add(mut counts[1], by: 2); }}"));
    let [Stmt { kind: StmtKind::Assign { place, value }, .. }] = body(&l, "count") else {
        panic!("{:?}", body(&l, "count"))
    };
    assert!(matches!(place.root, PlaceRoot::State(_)) && place.path.len() == 1, "{place:?}");
    assert!(place.check.is_some(), "a write to a state is held to its type");
    assert!(matches!(value.kind, ExprKind::CallRule { .. }), "{value:?}");
}

#[test]
fn a_body_ends_once() {
    let l = lir("state n: Int = 0;
        rule both(x: mut Int) = { if n == 0 { x = 1; return; } else { fail No; } }
        rule never(x: mut Int) = { x = 1; fail No; }
        rule reply(x: mut Int) -> Int = { x = 1; if n == 0 { return 1; } else { return 2; } }");
    for name in ["both", "never", "reply"] {
        let stmts = body(&l, name);
        assert!(!walk::diverges(&stmts[..stmts.len() - 1]), "{name}: nothing runs behind its end");
        assert!(walk::diverges(stmts), "{name}");
    }
}

#[test]
fn what_is_written_before_it_is_read_is_not_copied() {
    let l = lir("state n: Int = 0;
        rule put(k: Int) = { n = k; }
        rule first(x: mut Int) = { n = n + 1; x = n; x = x + 1; }
        rule read(x: mut Int) = { x = x + 1; }
        rule maybe(x: mut Int) = { if n == 9 { x = 1; } }
        rule left(x: mut Int) = { if n == 9 { return; } x = 1; }
        test t = {
          var a = 5; var b = 5; var c = 5; var d = 5;
          first(mut a); read(mut b); maybe(mut c); left(mut d);
          assert (a, b, c, d) == (2, 6, 5, 1);
          put(9);
          maybe(mut c); left(mut b);
          assert (b, c) == (6, 1);
        }");
    let copies = |name| {
        let given = |e: &Expr| matches!(&e.kind, ExprKind::Local(from) if from == "x");
        body(&l, name).iter().any(|s| matches!(&s.kind, StmtKind::Let { value, .. } if given(value)))
    };
    assert_eq!(["first", "read", "maybe", "left"].map(copies), [false, true, true, true]);
    assert_eq!(red(&l), []);
}

#[test]
fn a_rule_that_only_fails_leaves_nothing() {
    let l = lir("rule never(x: mut Int) = { x = 1; fail No; }
        test t = { var n = 5; never(mut n) -> fail No; assert n == 5; }");
    assert_eq!(red(&l), []);
}

#[test]
fn a_post_condition_reads_the_reply_and_what_is_left() {
    let rules = "
        @pre(by > 0)
        @post(n == old(n) + by, result == old(n))
        rule add(n: mut Int, by: Int) -> Int = { let was = n; n = n + by; return was; }

        @post(n == old(n) + by)
        rule add_wrong(n: mut Int, by: Int) = { n = n + by + 1; }

        @post(result == n)
        rule add_wrong_reply(n: mut Int, by: Int) -> Int = { let was = n; n = n + by; return was; }

        test kept = { var n = 1; assert add(mut n, by: 4) == 1 and n == 5; }
        test owed = { var n = 1; add(mut n, by: 0); }
        test left_wrong = { var n = 1; add_wrong(mut n, by: 4); }
        test told_wrong = { var n = 1; add_wrong_reply(mut n, by: 4); }";
    let wrong = [("m.owed", "E-CLAIM-PRE"), ("m.left_wrong", "E-CLAIM-POST"), ("m.told_wrong", "E-CLAIM-POST")];
    assert_eq!(red(&lir(rules)), wrong.map(|(name, code)| (name.to_string(), code)));
}

/// The checker refuses such a call. Whoever lowers a program that it has not seen gets an answer all the same.
#[test]
fn a_call_that_lends_what_nobody_asks_for_is_refused() {
    for call in ["add(n, by: 1)", "add(mut n, by: mut n)"] {
        let refused = lower(&program(&format!("{ADD}test t = {{ var n = 1; {call}; }}"))).unwrap_err();
        let said: Vec<_> = refused.iter().map(|d| (d.code, d.message.as_str())).collect();
        assert_eq!(
            said,
            [("E-UNSUPPORTED", "unsupported: a call that lends other places than the rule asks for")],
            "{call}"
        );
    }
}

/// What the library leaves in the place nobody here can say.
#[test]
fn a_foreign_body_that_changes_a_place_is_refused() {
    let p = program("pub rule bump(n: mut Int) = foreign c \"lib#bump\";");
    let refused = lower(&p).unwrap_err();
    let said: Vec<_> = refused.iter().map(|d| (d.code, d.message.as_str())).collect();
    assert_eq!(said, [("E-UNSUPPORTED", "unsupported: a `foreign` body that changes a place")]);
}
