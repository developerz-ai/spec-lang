//! Bodies made of nodes no source lowers to yet, from programs made by hand: what each gives, worked out by hand.

#![allow(clippy::panic, clippy::expect_used)]

mod support;

use spec_lang_ir::num::F64;
use spec_lang_ir::{FnId, Mentions, RuleId, StateId, TestId, TypeId};
use spec_lang_lir::build::{self, block, func, int, local, node, param, prim, rule, stmt, text};
use spec_lang_lir::node::*;
use spec_lang_lir::program::*;
use spec_lang_lir::{DTy, LTy, Lir, Prim};
use spec_lang_syntax::{FileId, Span};
use spec_lang_world::Automaton;
use support::{bun, lines, project, script};

const OPTION: TypeId = TypeId(0);
const RESULT: TypeId = TypeId(1);
/// `type Pair(left: Int, right: Option[Int]);`
const PAIR: TypeId = TypeId(2);
/// `state total: Int = 0;`, `state row: Array[Int, 3] = [1, 2, 3];`, `state few: List[Int]` of two at most.
const TOTAL: StateId = StateId(0);
const ROW: StateId = StateId(1);
const FEW: StateId = StateId(2);

/// Calls every function and rule named `c...`, a rule in a world of its own, and says what it gave.
const SCRIPT: &str = r#"
import { worldType } from "./src/machine.ts";
import { program } from "./src/program.ts";
import * as m from "./src/m.ts";
import * as rt from "./src/runtime/index.ts";
import { pretend } from "./test/pretend.ts";

for (const [name, call] of Object.entries(m)) {
  if (!/^c[0-9]+$/.test(name)) continue;
  const w = program.world(pretend());
  const ended = rt.outcome(() => {
    try {
      return (call as (w: unknown) => unknown)(w);
    } catch (e) {
      if (e instanceof rt.Stop) return `stop ${e.code}`;
      throw e;
    }
  });
  const said = ended.ok ? String(ended.value) : rt.failure.show(rt.failureValue(ended.failure));
  console.log(`${name} ${said}; ${worldType.show(program.value(w))}`);
}
"#;

fn nowhere() -> Span {
    Span { file: FileId(0), lo: 0, hi: 0 }
}

fn i(n: i128) -> Expr {
    int(n, LTy::Int)
}

fn x() -> Expr {
    local("x", LTy::Int)
}

fn state(id: StateId, ty: LTy) -> Expr {
    node(ExprKind::State(id), ty)
}

fn call(f: u32, args: Vec<Expr>, ty: LTy) -> Expr {
    node(ExprKind::CallFn { func: FnId(f), args: args.into_iter().map(Some).collect() }, ty)
}

fn place(root: PlaceRoot, path: Vec<PlaceStep>, ty: LTy, check: Option<DTy>) -> Place {
    Place { root, path, ty, check, trusted: false, key: None, around: Vec::new() }
}

fn assign(place: Place, value: Expr) -> Stmt {
    stmt(StmtKind::Assign { place, value })
}

fn ret(e: Expr) -> Stmt {
    stmt(StmtKind::Return(Some(e)))
}

fn var(name: &str, ty: LTy, value: Expr) -> Stmt {
    stmt(StmtKind::Let { name: name.into(), mutable: true, ty, check: None, value })
}

fn show(e: Expr) -> Expr {
    node(ExprKind::Interp(vec![Part::Show(e)]), LTy::Text)
}

fn some(tag: bool) -> PatStep {
    PatStep::Tag { path: Vec::new(), ty: OPTION, tag: u32::from(!tag) }
}

fn inside(ty: TypeId, tag: u32) -> Vec<PathStep> {
    vec![PathStep::VariantField { ty, tag, index: 0 }]
}

fn bind(name: &str, path: Vec<PathStep>, ty: LTy) -> PatStep {
    PatStep::Bind { name: name.into(), path, ty }
}

fn guard(kind: GuardKind, cond: Expr, name: &str, args: Vec<Expr>) -> Guard {
    Guard { cond, error: Refusal { name: name.into(), ty: None, args }, kind, span: nowhere(), via: Via::default() }
}

fn field(name: &str, ty: LTy, check: DTy) -> Field {
    Field { name: name.into(), ty, check, default: None, labels: Vec::new() }
}

/// The program of these functions and rules, with the type and the states above.
fn program(fns: Vec<Func>, rules: Vec<Rule>) -> Lir {
    let mut lir = build::lir(fns, rules);
    let value = |ty| vec![field("value", ty, DTy::Unit)];
    let sums: [&mut TypeDecl; 2] = lir.types.first_chunk_mut::<2>().expect("two").each_mut();
    for t in sums {
        if let TypeDef::Sum { variants } = &mut t.def {
            variants[0].fields = value(LTy::Unit);
        }
    }
    let option = || LTy::option(LTy::Int);
    let fields = vec![field("left", LTy::Int, DTy::Int), field("right", option(), DTy::Option(Box::new(DTy::Int)))];
    let pair = TypeDecl {
        info: build::info("Pair"),
        builtin: false,
        recursive: false,
        layout: None,
        view_of: None,
        sentence: None,
        def: TypeDef::Record { fields },
    };
    lir.types.push(pair);
    let ints = || LTy::list(LTy::Int);
    let len = |lo, hi| DTy::Len { of: Box::new(DTy::List(Box::new(DTy::Int))), lo, hi };
    let list = |n: i128| node(ExprKind::List((1..=n).map(i).collect()), ints());
    for (name, ty, check, init) in
        [("total", LTy::Int, DTy::Int, i(0)), ("row", ints(), len(3, 3), list(3)), ("few", ints(), len(0, 2), list(0))]
    {
        let role = StateRole::Program;
        lir.states.push(State { info: build::info(name), ty, check, init: Some(init), role, level: None });
    }
    lir
}

/// Runs the program; the lines are in the order of the names `c0`, `c1`, ..., each with the world after the call.
fn says(test: &str, lir: &Lir) -> Vec<String> {
    let mut lines = script(&project(test, lir), "says.ts", SCRIPT);
    let number = |l: &String| l[1..].split(' ').next().and_then(|n| n.parse::<u32>().ok());
    lines.sort_by_key(number);
    lines
        .iter()
        .map(|l| l.split_once(' ').expect("a name").1.replace("; World(m.total: 0, m.row: [1, 2, 3], m.few: [])", ""))
        .collect()
}

#[test]
fn try_call_gives_the_value_or_the_failure() {
    let half = {
        let fail = node(ExprKind::Fail { name: "Odd".into(), ty: None, args: vec![x()] }, LTy::Never);
        let odd = prim(Prim::Eq, vec![prim(Prim::IntMod, vec![x(), i(2)], LTy::Int), i(1)], LTy::Bool);
        let body = node(ExprKind::If { cond: Box::new(odd), then: Box::new(fail), els: Box::new(x()) }, LTy::Int);
        func("even", vec![param("x", LTy::Int, DTy::Int)], body)
    };
    let outcome = LTy::Outcome(Box::new(LTy::Int));
    let tried = |n| node(ExprKind::TryCall(Box::new(call(0, vec![i(n)], LTy::Int))), outcome.clone());
    let or_zero = |n| {
        let tag = |tag| PatStep::Tag { path: Vec::new(), ty: RESULT, tag };
        let ok = Pat { steps: vec![tag(0), bind("v", inside(RESULT, 0), LTy::Int)] };
        let arms = vec![
            Arm { pat: ok, value: prim(Prim::IntAdd, vec![local("v", LTy::Int), i(1)], LTy::Int) },
            Arm { pat: Pat { steps: vec![tag(1)] }, value: i(0) },
        ];
        node(ExprKind::Match { scrutinee: Box::new(tried(n)), arms }, LTy::Int)
    };
    let stops = {
        let too_far = prim(Prim::IntAdd, vec![i(i128::MAX), i(2)], LTy::Int);
        node(ExprKind::TryCall(Box::new(call(0, vec![too_far], LTy::Int))), outcome.clone())
    };
    let bodies = vec![show(tried(4)), show(tried(3)), or_zero(4), or_zero(3), show(stops)];
    let mut fns = vec![half];
    fns.extend(bodies.into_iter().enumerate().map(|(k, body)| func(&format!("c{k}"), Vec::new(), body)));
    assert_eq!(says("try", &program(fns, Vec::new())), ["Ok(4)", "Err(fail Odd(3))", "5", "0", "stop E-RUNTIME"]);
}

#[test]
fn a_match_of_statements_runs_the_arm_and_goes_on() {
    let option = LTy::option(LTy::Int);
    let y = || local("y", LTy::Int);
    let set_y = |n: Expr| assign(place(PlaceRoot::Local("y".into()), Vec::new(), LTy::Int, None), n);
    let b = |stmts| Block { stmts, ty: LTy::Unit, span: nowhere() };
    let v = || local("v", LTy::Int);
    let large = PatStep::Within { path: inside(OPTION, 0), lo: i(10), hi: i(20), inclusive: false, by: Prim::RangeHas };
    let arms = vec![
        // `Some(10..<20) => return 7;`
        StmtArm { pat: Pat { steps: vec![some(true), large] }, body: b(vec![ret(i(7))]) },
        StmtArm {
            pat: Pat { steps: vec![some(true), bind("v", inside(OPTION, 0), LTy::Int)] },
            body: b(vec![set_y(prim(Prim::IntAdd, vec![y(), v()], LTy::Int))]),
        },
        StmtArm { pat: Pat { steps: vec![some(false)] }, body: b(Vec::new()) },
    ];
    let scrutinee = local("o", option.clone());
    let body = block(vec![var("y", LTy::Int, i(100)), stmt(StmtKind::Match { scrutinee, arms }), ret(y())], LTy::Int);
    let picks = func("picks", vec![param("o", option.clone(), DTy::Option(Box::new(DTy::Int)))], body);
    let some = |n| node(ExprKind::Some(Box::new(i(n))), option.clone());
    let given = [some(3), some(10), some(20), node(ExprKind::None, option.clone())];
    let mut fns = vec![picks];
    fns.extend(
        given.into_iter().enumerate().map(|(k, o)| func(&format!("c{k}"), Vec::new(), call(0, vec![o], LTy::Int))),
    );
    assert_eq!(says("match", &program(fns, Vec::new())), ["103", "7", "120", "100"]);
}

#[test]
fn a_pattern_looks_into_a_record_and_a_name_it_binds_outlives_it() {
    let pair = LTy::Named(PAIR);
    let p = || local("p", pair.clone());
    let left = vec![PathStep::Field { ty: PAIR, index: 0 }];
    let right = [vec![PathStep::Field { ty: PAIR, index: 1 }], inside(OPTION, 0)].concat();
    let is_some = PatStep::Tag { path: vec![right[0].clone()], ty: OPTION, tag: 0 };
    // `p.is(Pair(1, right: Some(n))) and n > 5`
    let pat =
        Pat { steps: vec![PatStep::Equals { path: left, value: i(1) }, is_some, bind("n", right.clone(), LTy::Int)] };
    let n = node(ExprKind::Project { value: Box::new(p()), path: right }, LTy::Int);
    let held = node(
        ExprKind::Logic {
            op: Logic::And,
            left: Box::new(node(ExprKind::Is { value: Box::new(p()), pat }, LTy::Bool)),
            right: Box::new(prim(Prim::IntGt, vec![n, i(5)], LTy::Bool)),
        },
        LTy::Bool,
    );
    let holds = func("holds", vec![param("p", pair.clone(), DTy::Named(PAIR))], held);
    let made = |a, b: Option<i128>| {
        let some = |n| node(ExprKind::Some(Box::new(i(n))), LTy::option(LTy::Int));
        let right = b.map_or_else(|| node(ExprKind::None, LTy::option(LTy::Int)), some);
        node(ExprKind::Construct { ty: PAIR, tag: None, args: vec![Some(i(a)), Some(right)] }, pair.clone())
    };
    let given = [made(1, Some(6)), made(1, Some(5)), made(2, Some(6)), made(1, None)];
    let mut fns = vec![holds];
    fns.extend(
        given.into_iter().enumerate().map(|(k, p)| func(&format!("c{k}"), Vec::new(), call(0, vec![p], LTy::Bool))),
    );
    assert_eq!(says("record", &program(fns, Vec::new())), ["true", "false", "false", "false"]);
}

#[test]
fn a_range_in_a_pattern_keeps_the_order_of_its_type() {
    let float = |x: f64| node(ExprKind::Float(F64::new(x)), LTy::Float);
    let within = |lo: Expr, hi: Expr, inclusive, at: Expr| {
        let pat = Pat { steps: vec![PatStep::Within { path: Vec::new(), lo, hi, inclusive, by: Prim::RangeHasOf }] };
        node(ExprKind::Is { value: Box::new(at), pat }, LTy::Bool)
    };
    let of_float = |x| within(float(0.0), float(1.0), true, float(x));
    let of_time = |t| within(int(40, LTy::Time), int(60, LTy::Time), false, int(t, LTy::Time));
    let of_text = |t| within(text("b"), text("d"), true, text(t));
    let bodies = [
        of_float(1.0),
        of_float(f64::NAN),
        of_time(40),
        of_time(60),
        of_text("d"),
        // Above "d", though the first character is the same; and a character JavaScript's own order puts before.
        of_text("da"),
        within(text("\u{ff61}"), text("\u{1f600}"), true, text("\u{ffff}")),
    ];
    let fns = bodies.into_iter().enumerate().map(|(k, b)| func(&format!("c{k}"), Vec::new(), b)).collect();
    let expected = ["true", "false", "true", "false", "true", "false", "true"];
    assert_eq!(says("within", &program(fns, Vec::new())), expected);
}

#[test]
fn a_write_inside_an_array_stays_inside() {
    let ints = || LTy::list(LTy::Int);
    let at = |k: i128| place(PlaceRoot::State(ROW), vec![PlaceStep::ArrayIndex(i(k))], LTy::Int, Some(DTy::Int));
    let write = |k| block(vec![assign(at(k), i(9))], LTy::Unit);
    let few = || {
        let len = DTy::Len { of: Box::new(DTy::List(Box::new(DTy::Int))), lo: 0, hi: 2 };
        place(PlaceRoot::State(FEW), Vec::new(), ints(), Some(len))
    };
    let push = |n: i128| {
        let one = |k| stmt(StmtKind::Mutate { place: few(), op: Prim::ListPush, args: vec![i(k)], was: None });
        block((1..=n).map(one).collect(), LTy::Unit)
    };
    let read = |k| prim(Prim::ArrayIndex, vec![state(ROW, ints()), i(k)], LTy::Int);
    let zeros = prim(Prim::ArrayFill, vec![i(0), i(3)], ints());
    let bodies = [write(1), write(3), write(-1), push(2), push(3), read(2), read(3), show(zeros)];
    let rules = bodies.into_iter().enumerate().map(|(k, b)| rule(&format!("c{k}"), Vec::new(), b)).collect();
    let says = says("array", &program(Vec::new(), rules));
    let expected = [
        "null; World(m.total: 0, m.row: [1, 9, 3], m.few: [])",
        "stop E-CLAIM",
        "stop E-CLAIM",
        "null; World(m.total: 0, m.row: [1, 2, 3], m.few: [1, 2])",
        "stop E-CLAIM",
        "3",
        "stop E-CLAIM",
        "[0, 0, 0]",
    ];
    assert_eq!(says, expected);
}

/// Every clause of a rule says no for its own `x`; the first that does decides.
#[test]
fn the_guards_of_a_call_are_asked_in_their_order() {
    let above = |n| prim(Prim::IntGt, vec![x(), i(n)], LTy::Bool);
    let total = || state(TOTAL, LTy::Int);
    let set_total = |e| assign(place(PlaceRoot::State(TOTAL), Vec::new(), LTy::Int, Some(DTy::Int)), e);
    // `[1, 2, 3][x] > 0`, which fails `Missing` for x past 2.
    let row = || node(ExprKind::List(vec![i(1), i(2), i(3)]), LTy::list(LTy::Int));
    let is_there = || prim(Prim::IntGt, vec![prim(Prim::ListIndex, vec![row(), x()], LTy::Int), i(0)], LTy::Bool);
    let too_far = prim(Prim::IntAdd, vec![i(i128::MAX), i(1)], LTy::Int);

    let mut asked = rule(
        "asked",
        vec![param("x", LTy::Int, DTy::Int)],
        block(vec![set_total(prim(Prim::IntAdd, vec![total(), x()], LTy::Int)), ret(x())], LTy::Int),
    );
    asked.guards = vec![
        guard(GuardKind::Access, above(0), "NotFound", Vec::new()),
        guard(GuardKind::Edge, above(1), "Forbidden", Vec::new()),
        guard(GuardKind::Guard, above(3), "Low", vec![x(), text("less than 4")]),
        // Its data is evaluated only when it says no, which it never does.
        guard(GuardKind::Guard, above(-1), "Never", vec![too_far]),
    ];
    let mut there = func("there", vec![param("x", LTy::Int, DTy::Int)], x());
    there.guards = vec![guard(GuardKind::Guard, is_there(), "Absent", Vec::new())];
    let mut rules = vec![asked];
    for k in 0..=4 {
        let call = node(ExprKind::CallRule { rule: RuleId(0), args: vec![Some(i(k))] }, LTy::Int);
        rules.push(rule(&format!("c{k}"), Vec::new(), call));
    }
    let fns = vec![
        there,
        func("c5", Vec::new(), call(0, vec![i(2)], LTy::Int)),
        // A failure while a condition is evaluated is a no.
        func("c6", Vec::new(), call(0, vec![i(3)], LTy::Int)),
    ];
    let expected = [
        "fail NotFound",
        "fail Forbidden",
        "fail Low(2, \"less than 4\")",
        "fail Low(3, \"less than 4\")",
        "4; World(m.total: 4, m.row: [1, 2, 3], m.few: [])",
        "2",
        "fail Absent",
    ];
    assert_eq!(says("guards", &program(fns, rules)), expected);
}

/// Without what it kept, the 80th Fibonacci number takes some 10^16 calls.
#[test]
fn a_function_keeps_its_last_results() {
    let below = |n| call(0, vec![prim(Prim::IntSub, vec![x(), i(n)], LTy::Int)], LTy::Int);
    let sum = prim(Prim::IntAdd, vec![below(1), below(2)], LTy::Int);
    let small = prim(Prim::IntLt, vec![x(), i(2)], LTy::Bool);
    let body = node(ExprKind::If { cond: Box::new(small), then: Box::new(x()), els: Box::new(sum) }, LTy::Int);
    let mut fib = func("fib", vec![param("x", LTy::Int, DTy::Int)], body);
    fib.memo = Some(3);
    let fns = vec![fib, func("c0", Vec::new(), call(0, vec![i(80)], LTy::Int))];
    let lir = program(fns, Vec::new());
    assert_eq!(says("memo", &lir), ["23416728348467685"]);

    // Two are kept: the third puts the first out, which is then computed again.
    let computed = r#"
import * as rt from "./src/runtime/index.ts";
const kept = rt.memo<readonly [bigint], bigint>(2, () => rt.tuple(rt.int));
const computed: bigint[] = [];
for (const x of [1n, 2n, 1n, 3n, 1n, 2n]) {
  kept([x], () => {
    computed.push(x);
    return x;
  });
}
console.log(computed.join(" "));
"#;
    assert_eq!(script(&project("memo", &lir), "computed.ts", computed), ["1 2 3 1 2"]);
}

/// `@given(few = [1], few[0] = 5, total = 2, add(3))`: each in the world the ones before it left.
#[test]
fn a_test_starts_from_a_place_and_from_a_call() {
    let ints = || LTy::list(LTy::Int);
    let total = || state(TOTAL, LTy::Int);
    let whole = |id, ty| place(PlaceRoot::State(id), Vec::new(), ty, None);
    let add = prim(Prim::IntAdd, vec![total(), x()], LTy::Int);
    let add =
        rule("add", vec![param("x", LTy::Int, DTy::Int)], block(vec![assign(whole(TOTAL, LTy::Int), add)], LTy::Unit));
    let first = place(PlaceRoot::State(FEW), vec![PlaceStep::ListIndex(i(0))], LTy::Int, None);
    let call = |n| node(ExprKind::CallRule { rule: RuleId(0), args: vec![Some(i(n))] }, LTy::Unit);
    let given = |at: Place| {
        vec![
            Given::Place { place: whole(FEW, ints()), value: node(ExprKind::List(vec![i(1)]), ints()) },
            Given::Place { place: at, value: i(5) },
            Given::Place { place: whole(TOTAL, LTy::Int), value: i(2) },
            Given::Do(call(3)),
        ]
    };
    let sum = prim(Prim::IntAdd, vec![prim(Prim::ListSum, vec![state(FEW, ints())], LTy::Int), total()], LTy::Int);
    let holds = |n| prim(Prim::Eq, vec![sum.clone(), i(n)], LTy::Bool);
    let missing = place(PlaceRoot::State(FEW), vec![PlaceStep::ListIndex(i(1))], LTy::Int, None);
    let mut lir = program(Vec::new(), vec![add]);
    // 6 is the sum when the write that misses is left out.
    for (name, at, sum) in [("starts", first, 10), ("misses", missing, 6)] {
        let body = Block { stmts: vec![stmt(StmtKind::Assert(holds(sum)))], ty: LTy::Unit, span: nowhere() };
        let id = TestId(lir.tests.len() as u32);
        lir.tests.push(Test {
            info: build::info(name),
            params: Vec::new(),
            result: LTy::Unit,
            result_check: None,
            given: given(at),
            body,
            mentions: Mentions::default(),
        });
        lir.checks.push(Check {
            name: format!("m.{name}"),
            module: "m".into(),
            kind: CheckKind::Test,
            decl: format!("m.{name}"),
            what: CheckWhat::Test(id),
        });
    }
    let said = lines(&bun(&project("given", &lir), &["test/run.ts"]));
    assert!(said[0].contains("\"check\":\"m.starts\",\"status\":\"pass\""), "{said:?}");
    assert!(said[1].contains("\"check\":\"m.misses\",\"status\":\"fail\""), "{said:?}");
}

/// `re"[a-c]+x?"` and `re"é"`, in the ascending order of their texts.
#[test]
fn a_pattern_takes_a_text_whole() {
    let patterns = ["[a-c]+x?", "\u{e9}|\u{1f600}{2}"];
    let re = |n| int(n, LTy::Regex);
    let reads = |t: &str, n| prim(Prim::TextMatches, vec![text(t), re(n)], LTy::Bool);
    let same = |a, b| prim(Prim::Eq, vec![re(a), re(b)], LTy::Bool);
    let both = node(ExprKind::List(vec![re(1), re(0)]), LTy::list(LTy::Regex));
    let bodies = [
        reads("abc", 0),
        reads("ax", 0),
        reads("axx", 0),
        reads("", 0),
        reads("abd", 0),
        reads("\u{e9}", 1),
        reads("\u{1f600}\u{1f600}", 1),
        reads("\u{1f600}", 1),
        same(0, 0),
        same(0, 1),
        show(prim(Prim::SetOfList, vec![both], LTy::set(LTy::Regex))),
    ];
    let fns = bodies.into_iter().enumerate().map(|(k, b)| func(&format!("c{k}"), Vec::new(), b)).collect();
    let mut lir = program(fns, Vec::new());
    let made = |t: &str| Pattern { text: t.into(), automaton: Automaton::compile(t).expect("a pattern") };
    lir.patterns = patterns.map(made).into();
    // A module may be called as the file of the patterns is.
    lir.modules[1].name = "patterns".into();
    let said = script(&project("patterns", &lir), "says.ts", &SCRIPT.replace("./src/m.ts", "./src/patterns-module.ts"));
    let expected =
        "true true false false false true true false true false Set(re\"[a-c]+x?\", re\"\u{e9}|\u{1f600}{2}\")";
    let gave = |l: &String| l.split_once(' ').expect("a name").1.split(';').next().map(str::to_string);
    let mut lines: Vec<&String> = said.iter().collect();
    lines.sort_by_key(|l| (l.find(' '), l.as_str()));
    assert_eq!(lines.into_iter().filter_map(gave).collect::<Vec<_>>().join(" "), expected);
}
