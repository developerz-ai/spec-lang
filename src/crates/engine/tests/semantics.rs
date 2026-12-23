//! The engine's meaning, one rule of the card or library per test.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_engine::{Halt, Interp, Outcome, Value};
use spec_lang_ir::load_sources;
use spec_lang_types::Checked;

fn program(src: &str) -> Checked {
    let text = format!("use cli;\n{src}");
    match load_sources(vec![("m".into(), "m.slg".into(), text)]) {
        Ok(p) => Checked::typed(p).unwrap(),
        Err(f) => panic!("{}", f.render()),
    }
}

fn rule(p: &Checked, name: &str) -> spec_lang_ir::RuleId {
    spec_lang_ir::RuleId(p.prog.rules.iter().position(|r| r.info.name == name).unwrap() as u32)
}

fn func(p: &Checked, name: &str) -> spec_lang_ir::FnId {
    spec_lang_ir::FnId(p.prog.fns.iter().position(|r| r.info.name == name).unwrap() as u32)
}

fn call(p: &Checked, it: &mut Interp<'_>, name: &str, args: Vec<Value>) -> Result<Value, Halt> {
    it.call_fn(func(p, name), &[], args.into_iter().map(Some).collect())
}

#[test]
fn a_failing_rule_leaves_the_world_and_output_unchanged() {
    let p = program(
        "state n: Int = 0;\n@guard(n < 1 else Full)\nrule up() = { n = n + 1; out.line(\"up\"); }\n\
         rule twice() = { n = n + 1; out.line(\"a\"); fail Late; }",
    );
    let mut it = Interp::new(&p).unwrap();
    assert!(matches!(it.step(rule(&p, "up"), vec![]).unwrap(), Outcome::Ok(Value::Unit)));
    assert!(matches!(it.step(rule(&p, "up"), vec![]).unwrap(), Outcome::Refused(f) if f.name == "Full"));
    assert!(matches!(it.step(rule(&p, "twice"), vec![]).unwrap(), Outcome::Refused(f) if f.name == "Late"));
    assert_eq!(it.world.states[0], Value::Int(1));
    // The `out` pretend kept the committed line only.
    assert_eq!(it.handlers[0], vec![Value::list(vec![Value::text("up")])]);
}

#[test]
fn guards_run_in_order_and_a_failure_inside_one_is_its_error() {
    let p = program(
        "state m: Map[Int, Int];\n@guard(m[k] > 0 else Second, k in m else First)\nrule r(k: Int) = { return; }",
    );
    let mut it = Interp::new(&p).unwrap();
    assert!(matches!(it.step(rule(&p, "r"), vec![Value::Int(3)]).unwrap(), Outcome::Refused(f) if f.name == "Second"));
}

#[test]
fn missing_keys_fail_and_else_handles_them() {
    let p = program(
        "fn get(m: Map[Int, Text], k: Int) -> Text = m[k];\nfn given(m: Map[Int, Text], k: Int) -> Text = m[k] else \"-\";\n\
         fn opt(m: Map[Int, Text], k: Int) -> Text = m.get(k) else \"-\";",
    );
    let mut it = Interp::new(&p).unwrap();
    let empty = Value::Map(Default::default());
    assert!(
        matches!(call(&p, &mut it, "get", vec![empty.clone(), Value::Int(1)]), Err(Halt::Fail(f)) if f.name == "Missing")
    );
    assert_eq!(call(&p, &mut it, "given", vec![empty.clone(), Value::Int(1)]).unwrap(), Value::text("-"));
    assert_eq!(call(&p, &mut it, "opt", vec![empty, Value::Int(1)]).unwrap(), Value::text("-"));
}

#[test]
fn claims_are_checked_at_construction_and_on_arguments() {
    let p = program(
        "type Small = Int where self < 10;\ntype Box(n: Small);\nfn make(n: Int) -> Box = Box(n);\nfn id(s: Small) -> Small = s;",
    );
    let mut it = Interp::new(&p).unwrap();
    assert!(matches!(call(&p, &mut it, "make", vec![Value::Int(10)]), Err(Halt::Fatal(d)) if d.code == "E-CLAIM"));
    assert!(matches!(call(&p, &mut it, "id", vec![Value::Int(11)]), Err(Halt::Fatal(d)) if d.code == "E-CLAIM"));
    assert!(call(&p, &mut it, "make", vec![Value::Int(9)]).is_ok());
}

#[test]
fn text_counts_code_points_and_trims_unicode_white_space() {
    let p = program("fn n(t: Text) -> Int = t.trim().size;\nfn show(x: Int) -> Text = \"<{x}>\";");
    let mut it = Interp::new(&p).unwrap();
    assert_eq!(call(&p, &mut it, "n", vec![Value::text("\u{3000}é😀\u{85}")]).unwrap(), Value::Int(2));
    assert_eq!(call(&p, &mut it, "n", vec![Value::text("\u{FEFF}")]).unwrap(), Value::Int(1));
    assert_eq!(call(&p, &mut it, "show", vec![Value::Int(-3)]).unwrap(), Value::text("<-3>"));
}

#[test]
fn collections_are_ordered_and_sort_is_stable() {
    let p = program(
        "fn keys(s: Set[Int]) -> Text = s.sort(it).map(x => \"{x}\").join(\",\");\n\
         fn by_len(xs: List[Text]) -> List[Text] = xs.sort(it.size);",
    );
    let mut it = Interp::new(&p).unwrap();
    let s: std::collections::BTreeSet<Value> = [3, 1, 2].into_iter().map(Value::Int).collect();
    assert_eq!(call(&p, &mut it, "keys", vec![Value::Set(s.into())]).unwrap(), Value::text("1,2,3"));
    let xs = Value::list(vec![Value::text("bb"), Value::text("a"), Value::text("cc"), Value::text("d")]);
    let want = Value::list(vec![Value::text("a"), Value::text("d"), Value::text("bb"), Value::text("cc")]);
    assert_eq!(call(&p, &mut it, "by_len", vec![xs]).unwrap(), want);
}

#[test]
fn integers_stop_instead_of_wrapping() {
    let p = program("fn sq(x: Int) -> Int = x * x;\nfn m(x: Int) -> Int = x mod 3;");
    let mut it = Interp::new(&p).unwrap();
    assert!(
        matches!(call(&p, &mut it, "sq", vec![Value::Int(i128::MAX)]), Err(Halt::Fatal(d)) if d.code == "E-RUNTIME")
    );
    assert_eq!(call(&p, &mut it, "m", vec![Value::Int(-1)]).unwrap(), Value::Int(2));
}

#[test]
fn a_name_that_stands_twice_in_a_pattern_is_bound_once_and_then_compared() {
    let p = program(
        "type Move = Go(from: Int, to: Int) | Stay;\nfn twins(p: (Int, Int)) -> Bool = p.is((n, n));\n\
         fn round(m: Move) -> Int = match m { Go(n, to: n) => n; Go(_, _) => -1; Stay => 0; }\n\
         fn rounds() -> List[Int] = [round(Go(4, to: 4)), round(Go(4, to: 5)), round(Stay)];",
    );
    let mut it = Interp::new(&p).unwrap();
    let pair = |a, b| Value::Tuple(std::rc::Rc::new(vec![Value::Int(a), Value::Int(b)]));
    assert_eq!(call(&p, &mut it, "twins", vec![pair(2, 2)]).unwrap(), Value::Bool(true));
    assert_eq!(call(&p, &mut it, "twins", vec![pair(2, 3)]).unwrap(), Value::Bool(false));
    assert_eq!(call(&p, &mut it, "rounds", vec![]).unwrap(), Value::list([4, -1, 0].map(Value::Int).to_vec()));
}

#[test]
fn a_claim_in_a_type_argument_is_checked_where_the_type_is_written() {
    let p = program(
        "type Small = 1..=3;\ntype Pair[T](first: T, second: T);\nstate best: Pair[Small] = Pair(1, 2);\n\
         rule take(n: Int) = { best = Pair(1, n); }\nrule raise(n: Int) = { best.second = n; }\n\
         fn twin[T](x: T) -> Pair[T] = Pair(x, x);\nfn of_small(n: Int) -> Pair[Int] = twin[Small](n);\n\
         fn built(n: Int) -> Pair[Int] = Pair[Small](n, 1);\nfn free(n: Int) -> Pair[Int] = twin(n);",
    );
    let mut it = Interp::new(&p).unwrap();
    let broken = |h: Halt| assert!(format!("{h:?}").contains("E-CLAIM"), "{h:?}");
    for name in ["take", "raise"] {
        assert!(matches!(it.step(rule(&p, name), vec![Value::Int(3)]).unwrap(), Outcome::Ok(_)), "{name}");
        broken(it.step(rule(&p, name), vec![Value::Int(4)]).unwrap_err());
    }
    for name in ["of_small", "built"] {
        call(&p, &mut it, name, vec![Value::Int(3)]).unwrap();
        broken(call(&p, &mut it, name, vec![Value::Int(4)]).unwrap_err());
    }
    call(&p, &mut it, "free", vec![Value::Int(4)]).unwrap();
}

#[test]
fn unsupported_forms_are_errors_with_a_place() {
    let f = load_sources(vec![("m".into(), "m.slg".into(), "const t = re\"3kg\";\n".into())]).unwrap_err();
    assert_eq!(f.errors[0].code, "E-UNSUPPORTED");
    assert!(f.errors[0].human(&f.sources).contains("m.slg:1:11"));
}

#[test]
fn a_foreign_body_blocks_after_its_arguments_are_checked() {
    let p = program(
        "type Small = Int where self < 3;\nfn native(x: Small) -> Int = foreign c \"lib#native\";\n\
         state n: Int = 0;\nrule draw() = foreign c \"lib#draw\";\nrule present() = { n = 1; draw(); }",
    );
    let mut it = Interp::new(&p).unwrap();
    assert!(matches!(call(&p, &mut it, "native", vec![Value::Int(5)]), Err(Halt::Fatal(d)) if d.code == "E-CLAIM"));
    let blocked = call(&p, &mut it, "native", vec![Value::Int(1)]);
    assert!(
        matches!(&blocked, Err(Halt::Blocked(d)) if d.code == "B-FOREIGN" && d.found.as_deref() == Some("foreign c \"lib#native\"")),
        "{blocked:?}"
    );
    // A rule that reaches one is blocked, and its writes are undone like a failure's.
    assert!(matches!(it.step(rule(&p, "present"), vec![]), Err(Halt::Blocked(d)) if d.message.contains("m.draw")));
    assert_eq!(it.world.states[0], Value::Int(0));
}

#[test]
fn a_handled_inner_refusal_undoes_the_inner_rules_writes_and_lines() {
    let p = program(
        "state n: Int = 0;\n\
         rule inner() -> Int = { n = n + 5; out.line(\"inner\"); fail No; }\n\
         rule outer() -> Int = { n = 1; out.line(\"outer\"); let got = inner() else -1; n = n + 1; return got; }",
    );
    let mut it = Interp::new(&p).unwrap();
    assert!(matches!(it.step(rule(&p, "outer"), vec![]).unwrap(), Outcome::Ok(Value::Int(-1))));
    assert_eq!(it.world.states[0], Value::Int(2));
    assert_eq!(it.handlers[0], vec![Value::list(vec![Value::text("outer")])]);
}

#[test]
fn a_tuple_of_one_is_not_its_item() {
    let p = program(
        "fn one(t: (Int,)) -> Int = match t { (y,) => y; }\n\
         fn shown(n: Int) -> Text = \"{(n,)} {(n, n)}\";\n\
         fn grouped(n: Int) -> Int = match n { (y) => y; }",
    );
    let mut it = Interp::new(&p).unwrap();
    let tuple = |xs: &[i128]| Value::Tuple(std::rc::Rc::new(xs.iter().map(|n| Value::Int(*n)).collect()));
    assert_eq!(call(&p, &mut it, "one", vec![tuple(&[7])]).unwrap(), Value::Int(7));
    assert_eq!(call(&p, &mut it, "shown", vec![Value::Int(2)]).unwrap(), Value::text("(2,) (2, 2)"));
    assert_eq!(call(&p, &mut it, "grouped", vec![Value::Int(2)]).unwrap(), Value::Int(2));
}

#[test]
fn the_empty_group_is_a_pattern_of_its_one_value() {
    let p = program("fn f(o: Option[()]) -> Int = match o { Some(()) => 1; none => 2; }");
    let mut it = Interp::new(&p).unwrap();
    let some = Value::Variant(p.prog.option_type, spec_lang_ir::SOME_TAG, std::rc::Rc::new(vec![Value::Unit]));
    assert_eq!(call(&p, &mut it, "f", vec![some]).unwrap(), Value::Int(1));
}

#[test]
fn a_rule_set_holds_each_rule_once() {
    let p = program("rule a() = { }\nrule b() = { }\nlaw l(t: Trace[b | a | b | a]) = t.steps.size >= 0;");
    let (_, traced) = p.prog.laws[0].trace().unwrap();
    assert_eq!(traced.rules, [rule(&p, "b"), rule(&p, "a")]);
}

#[test]
fn a_write_keeps_every_type_around_it() {
    let p = program(
        "type Raw(lo: Int, hi: Int);\ntype Span = Raw where self.lo <= self.hi;\n\
         state spans: Map[1..=3, Span] where self.size < 3;\n\
         rule put(k: Int, lo: Int) = { spans[k] = Raw(lo, hi: 5); }\n\
         rule move(k: Int, lo: Int) = { spans[k].lo = lo; }",
    );
    let mut it = Interp::new(&p).unwrap();
    let mut step = |name: &str, k: i128, n: i128| it.step(rule(&p, name), vec![Value::Int(k), Value::Int(n)]);
    let broken = |r: Result<Outcome, Halt>| matches!(r, Err(Halt::Fatal(d)) if d.code == "E-CLAIM");
    assert!(step("put", 1, 0).is_ok() && step("put", 2, 0).is_ok());
    assert!(step("move", 1, 5).is_ok());
    // The value's own type, the key's, the record's claim, the map's.
    assert!(broken(step("put", 1, 6)));
    assert!(broken(step("put", 9, 0)));
    assert!(broken(step("move", 1, 6)));
    assert!(broken(step("put", 3, 0)));
    assert!(matches!(step("move", 3, 0).unwrap(), Outcome::Refused(f) if f.name == "Missing"));
    let world = spec_lang_engine::display::show(&p.prog, &it.world.states[0]);
    assert_eq!(world, "Map(1 -> Raw(5, hi: 5), 2 -> Raw(0, hi: 5))");
}

#[test]
fn a_fork_has_the_world_of_its_base_and_a_full_budget() {
    let p = program("state n: Int = 1;\nrule up() = { n = n + 1; }\nrule spin() = { while true { } }");
    let mut it = Interp::new(&p).unwrap();
    it.step(rule(&p, "up"), vec![]).unwrap();
    let mut other = it.fork();
    let Err(Halt::Fatal(d)) = it.step(rule(&p, "spin"), vec![]) else { panic!("it ended") };
    assert_eq!(
        (d.code, d.message.as_str()),
        ("E-RUNTIME", "the evaluation budget ran out (a loop that does not end?)")
    );
    assert_eq!(it.steps_left(), 0);
    other.step(rule(&p, "up"), vec![]).unwrap();
    assert_eq!((&it.world.states[0], &other.world.states[0]), (&Value::Int(2), &Value::Int(3)));
}
