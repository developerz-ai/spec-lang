//! Nodes that no line of `values.tsv` has: a `match` of statements, patterns of records and ranges, `try_call`, what a
//! name bound by `.is(..)` stands for, a guard's data, a parameter that is a function or is trusted.

use super::{End, Gives, Made};
use crate::build::{func, info, int, local, node, param, prim, stmt, text};
use crate::node::{Arm, Block, Expr, ExprKind, Lambda, LambdaBody, Part, Pat, PatStep, PathStep, StmtArm, StmtKind};
use crate::program::{Func, Guard, GuardKind, Param, Refusal, TypeDecl, TypeDef};
use crate::{DTy, Field, LTy, Lir, Prim};
use spec_lang_ir::{ERR_TAG, FnId, OK_TAG, SOME_TAG, TypeId};

/// The arguments of a call, and what it must give.
type Case = (Vec<Expr>, Gives<'static>);

/// `type Point(x: Int, y: Int);`
const POINT: TypeId = TypeId(3);
/// `type Link(value: Int, next: Option[Link]);`
const LINK: TypeId = TypeId(4);
/// The language's own.
const OPTION: TypeId = TypeId(0);
const RESULT: TypeId = TypeId(1);

fn n(value: i128) -> Expr {
    int(value, LTy::Int)
}

fn at(name: &str) -> Expr {
    local(name, LTy::Int)
}

fn two(op: Prim, a: Expr, b: Expr) -> Expr {
    let ty = if matches!(op, Prim::IntLt | Prim::IntGt | Prim::Eq) { LTy::Bool } else { LTy::Int };
    prim(op, vec![a, b], ty)
}

fn gives(e: Expr) -> Block {
    let (ty, span) = (e.ty.clone(), e.span);
    Block { stmts: vec![stmt(StmtKind::Return(Some(e)))], ty, span }
}

fn bind(name: &str, path: Vec<PathStep>) -> PatStep {
    PatStep::Bind { name: name.into(), path, ty: LTy::Int }
}

fn fails(name: &str, args: Vec<Expr>) -> Expr {
    node(ExprKind::Fail { name: name.into(), ty: None, args }, LTy::Never)
}

/// A function of `n`.
fn of_n(name: &str, body: Expr) -> Func {
    func(name, vec![param("n", LTy::Int, DTy::Int)], body)
}

fn call(id: u32, arg: Expr, ty: LTy) -> Expr {
    node(ExprKind::CallFn { func: FnId(id), args: vec![Some(arg)] }, ty)
}

/// `match n { 0 => { return 0; } 1..=9 => { return 1; } -9..<0 => { return -1; } _ => {} } return 100;`
fn a_match_of_statements() -> Func {
    let within = |lo: i128, hi: i128, inclusive| PatStep::Within {
        path: Vec::new(),
        lo: n(lo),
        hi: n(hi),
        inclusive,
        by: Prim::RangeHas,
    };
    let arm = |steps: Vec<PatStep>, body: Block| StmtArm { pat: Pat { steps }, body };
    let arms = vec![
        arm(vec![PatStep::Equals { path: Vec::new(), value: n(0) }], gives(n(0))),
        arm(vec![within(1, 9, true)], gives(n(1))),
        arm(vec![within(-9, 0, false)], gives(n(-1))),
        arm(Vec::new(), Block { stmts: Vec::new(), ty: LTy::Unit, span: n(0).span }),
    ];
    let mut body = gives(n(100));
    body.stmts.insert(0, stmt(StmtKind::Match { scrutinee: at("n"), arms }));
    of_n("a_match_of_statements", node(ExprKind::Block(body), LTy::Int))
}

/// `match p { Point(0, y) => y; Point(x, y: 0) => 0 - x; _ => 99 }`
fn a_pattern_of_a_record() -> Func {
    let field = |index| vec![PathStep::Field { ty: POINT, index }];
    let zero = |index| PatStep::Equals { path: field(index), value: n(0) };
    let arm = |steps: Vec<PatStep>, value: Expr| Arm { pat: Pat { steps }, value };
    let arms = vec![
        arm(vec![zero(0), bind("y", field(1))], at("y")),
        arm(vec![bind("x", field(0)), zero(1)], two(Prim::IntSub, n(0), at("x"))),
        arm(Vec::new(), n(99)),
    ];
    let point = local("p", LTy::Named(POINT));
    let body = node(ExprKind::Match { scrutinee: Box::new(point), arms }, LTy::Int);
    func("a_pattern_of_a_record", vec![param("p", LTy::Named(POINT), DTy::Named(POINT))], body)
}

/// `match p { Point(x, y) => x }`: nobody reads `y`.
fn a_name_that_nobody_reads() -> Func {
    let field = |index| vec![PathStep::Field { ty: POINT, index }];
    let arm = Arm { pat: Pat { steps: vec![bind("x", field(0)), bind("y", field(1))] }, value: at("x") };
    let point = Box::new(local("p", LTy::Named(POINT)));
    let body = node(ExprKind::Match { scrutinee: point, arms: vec![arm] }, LTy::Int);
    func("a_name_that_nobody_reads", vec![param("p", LTy::Named(POINT), DTy::Named(POINT))], body)
}

/// `match l { Link(_, Some(Link(v, _))) => v; _ => -1 }`: through the field by which a type holds itself.
fn a_pattern_of_a_type_in_itself() -> Func {
    let next = vec![PathStep::Field { ty: LINK, index: 1 }];
    let inner = PathStep::VariantField { ty: OPTION, tag: SOME_TAG, index: 0 };
    let value = [&next[..], &[inner, PathStep::Field { ty: LINK, index: 0 }]].concat();
    let is_some = PatStep::Tag { path: next, ty: OPTION, tag: SOME_TAG };
    let arms = vec![
        Arm { pat: Pat { steps: vec![is_some, bind("v", value)] }, value: at("v") },
        Arm { pat: Pat { steps: Vec::new() }, value: n(-1) },
    ];
    let body = ExprKind::Match { scrutinee: Box::new(local("l", LTy::Named(LINK))), arms };
    let l = param("l", LTy::Named(LINK), DTy::Named(LINK));
    func("a_pattern_of_a_type_in_itself", vec![l], node(body, LTy::Int))
}

/// `fn risky(n: 0..=9)`: fails `Big(n)` past 2; else `n`.
fn risky() -> Func {
    let big = two(Prim::IntGt, at("n"), n(2));
    let body =
        ExprKind::If { cond: Box::new(big), then: Box::new(fails("Big", vec![at("n")])), els: Box::new(at("n")) };
    func("risky", vec![digit()], node(body, LTy::Int))
}

/// `n: 0..=9`
fn digit() -> Param {
    param("n", LTy::Int, DTy::Range { lo: 0, hi: 9, inclusive: true })
}

/// A parameter that its callers have made sure of is not asked again, whatever it is.
fn a_trusted_parameter() -> Func {
    func("a_trusted_parameter", vec![Param { trusted: true, ..digit() }], at("n"))
}

fn tried(risky: u32) -> Expr {
    let ty = LTy::Outcome(Box::new(LTy::Int));
    node(ExprKind::TryCall(Box::new(call(risky, at("n"), LTy::Int))), ty)
}

/// `match try_call(risky(n)) { Ok(v) => v; Err(_) => -1 }`
fn a_match_of_what_was_tried(risky: u32) -> Func {
    let value = vec![PathStep::VariantField { ty: RESULT, tag: OK_TAG, index: 0 }];
    let is = |tag| PatStep::Tag { path: Vec::new(), ty: RESULT, tag };
    let arms = vec![
        Arm { pat: Pat { steps: vec![is(OK_TAG), bind("v", value)] }, value: at("v") },
        Arm { pat: Pat { steps: vec![is(ERR_TAG)] }, value: n(-1) },
    ];
    let body = ExprKind::Match { scrutinee: Box::new(tried(risky)), arms };
    of_n("a_match_of_what_was_tried", node(body, LTy::Int))
}

/// `if try_call(risky(n)).is(Ok(_)) then 1 else 0`
fn a_question_whether_it_went_well(risky: u32) -> Func {
    let ok = Pat { steps: vec![PatStep::Tag { path: Vec::new(), ty: RESULT, tag: OK_TAG }] };
    let went_well = node(ExprKind::Is { value: Box::new(tried(risky)), pat: ok }, LTy::Bool);
    let body = ExprKind::If { cond: Box::new(went_well), then: Box::new(n(1)), els: Box::new(n(0)) };
    of_n("a_question_whether_it_went_well", node(body, LTy::Int))
}

/// `if o.is(Some(v)) then v else 0`
fn a_name_bound_by_a_question() -> Func {
    let o = || Box::new(local("o", LTy::option(LTy::Int)));
    let some = Pat { steps: vec![PatStep::Tag { path: Vec::new(), ty: OPTION, tag: SOME_TAG }] };
    let path = vec![PathStep::VariantField { ty: OPTION, tag: SOME_TAG, index: 0 }];
    let body = ExprKind::If {
        cond: Box::new(node(ExprKind::Is { value: o(), pat: some }, LTy::Bool)),
        then: Box::new(node(ExprKind::Project { value: o(), path }, LTy::Int)),
        els: Box::new(n(0)),
    };
    let o = param("o", LTy::option(LTy::Int), DTy::Option(Box::new(DTy::Int)));
    func("a_name_bound_by_a_question", vec![o], node(body, LTy::Int))
}

/// `@guard(n < 5 else Closed(6 mod (n mod 2)))`: the data is computed only for a no, and may fail itself.
fn a_guard_with_data() -> Func {
    let mut f = of_n("a_guard_with_data", at("n"));
    let data = two(Prim::IntMod, n(6), two(Prim::IntMod, at("n"), n(2)));
    f.guards.push(Guard {
        cond: two(Prim::IntLt, at("n"), n(5)),
        error: Refusal { name: "Closed".into(), ty: None, args: vec![data] },
        kind: GuardKind::Access,
        span: n(0).span,
        via: Default::default(),
    });
    f
}

/// `fn twice(f: Int -> Int, n: Int) -> Int = f(f(n));`
fn a_parameter_that_is_a_function() -> Func {
    let ty = LTy::func(vec![LTy::Int], LTy::Int);
    let f = |arg: Expr| {
        let callee = Box::new(local("f", LTy::func(vec![LTy::Int], LTy::Int)));
        node(ExprKind::CallLambda { callee, args: vec![arg] }, LTy::Int)
    };
    let check = DTy::Func(vec![LTy::Int], Box::new(LTy::Int));
    let params = vec![param("f", ty, check), param("n", LTy::Int, DTy::Int)];
    func("a_parameter_that_is_a_function", params, f(f(at("n"))))
}

/// `x => x + k`, given to `twice`.
fn a_function_given(twice: u32) -> Func {
    let lambda = Lambda {
        params: vec![("x".into(), LTy::Int)],
        captures: vec![("k".into(), LTy::Int)],
        result: LTy::Int,
        body: LambdaBody::Expr(two(Prim::IntAdd, at("x"), at("k"))),
    };
    let lambda = node(ExprKind::Lambda(Box::new(lambda)), LTy::func(vec![LTy::Int], LTy::Int));
    let args = vec![Some(lambda), Some(n(10))];
    let body = node(ExprKind::CallFn { func: FnId(twice), args }, LTy::Int);
    func("a_function_given", vec![param("k", LTy::Int, DTy::Int)], body)
}

/// `@memo(size: 3)`: the numbers of Fibonacci, by their recurrence.
fn a_memo(own: u32) -> Func {
    let before = |k: i128| call(own, two(Prim::IntSub, at("n"), n(k)), LTy::Int);
    let small = Box::new(two(Prim::IntLt, at("n"), n(2)));
    let sum = Box::new(two(Prim::IntAdd, before(1), before(2)));
    let mut f = of_n("a_memo", node(ExprKind::If { cond: small, then: Box::new(at("n")), els: sum }, LTy::Int));
    f.memo = Some(3);
    f
}

/// `-(n * 3 - (n - 1)) + 1`, of whose results the optimiser knows that each is an `Int`.
fn arithmetic_that_fits() -> Func {
    let fits = |op: Prim, args: Vec<Expr>| node(ExprKind::Prim { op, args, fits: true, divides: false }, LTy::Int);
    let less = fits(Prim::IntSub, vec![at("n"), n(1)]);
    let inner = fits(Prim::IntSub, vec![fits(Prim::IntMul, vec![at("n"), n(3)]), less]);
    of_n("arithmetic_that_fits", fits(Prim::IntAdd, vec![fits(Prim::IntNeg, vec![inner]), n(1)]))
}

/// Functions of these nodes, and how each call of them ends.
pub fn bodies() -> (Lir, Vec<End<'static>>) {
    const RISKY: u32 = 4;
    const TWICE: u32 = 11;
    const MEMO: u32 = 13;
    let value = |x: i128| Gives::Value(n(x));
    let ints =
        |cases: Vec<(i128, Gives<'static>)>| -> Vec<Case> { cases.into_iter().map(|(x, g)| (vec![n(x)], g)).collect() };
    let point = |x: i128, y: i128| {
        let args = vec![Some(n(x)), Some(n(y))];
        vec![node(ExprKind::Construct { ty: POINT, tag: None, args }, LTy::Named(POINT))]
    };
    let link = |x: i128, next: Option<Expr>| {
        let ty = LTy::option(LTy::Named(LINK));
        let next = next.map_or(ExprKind::None, |l| ExprKind::Some(Box::new(l)));
        let args = vec![Some(n(x)), Some(node(next, ty))];
        node(ExprKind::Construct { ty: LINK, tag: None, args }, LTy::Named(LINK))
    };
    let some = |x: Expr| vec![node(ExprKind::Some(Box::new(x)), LTy::option(LTy::Int))];
    let shown = of_n("what_was_tried", node(ExprKind::Interp(vec![Part::Show(tried(RISKY))]), LTy::Text));
    let fns: Vec<(Func, Vec<Case>)> = vec![
        (
            a_match_of_statements(),
            ints(vec![(0, value(0)), (9, value(1)), (-9, value(-1)), (-10, value(100)), (10, value(100))]),
        ),
        (
            a_pattern_of_a_record(),
            vec![(point(0, 5), value(5)), (point(4, 0), value(-4)), (point(0, 0), value(0)), (point(1, 1), value(99))],
        ),
        (a_name_that_nobody_reads(), vec![(point(3, 4), value(3))]),
        (
            a_pattern_of_a_type_in_itself(),
            vec![(vec![link(1, None)], value(-1)), (vec![link(1, Some(link(2, None)))], value(2))],
        ),
        (risky(), ints(vec![(2, value(2)), (3, Gives::Fail("Big", vec![n(3)])), (-1, Gives::Stop("E-CLAIM"))])),
        (shown, ints(vec![(1, Gives::Value(text("Ok(1)"))), (3, Gives::Value(text("Err(fail Big(3))")))])),
        (
            a_match_of_what_was_tried(RISKY),
            // A stop is not caught.
            ints(vec![(1, value(1)), (3, value(-1)), (-1, Gives::Stop("E-CLAIM"))]),
        ),
        (a_question_whether_it_went_well(RISKY), ints(vec![(1, value(1)), (3, value(0))])),
        (
            a_name_bound_by_a_question(),
            vec![(some(n(4)), value(4)), (vec![node(ExprKind::None, LTy::option(LTy::Int))], value(0))],
        ),
        (a_trusted_parameter(), ints(vec![(9, value(9)), (99, value(99))])),
        (
            a_guard_with_data(),
            ints(vec![
                (4, value(4)),
                (9, Gives::Fail("Closed", vec![n(0)])),
                (6, Gives::Fail("DivByZero", Vec::new())),
            ]),
        ),
        (a_parameter_that_is_a_function(), Vec::new()),
        (a_function_given(TWICE), ints(vec![(3, value(16))])),
        (a_memo(MEMO), ints(vec![(1, value(1)), (25, value(75025)), (10, value(55))])),
        (arithmetic_that_fits(), ints(vec![(5, value(-10)), (-2, value(4))])),
    ];
    let mut made = Made::default();
    for (i, (f, cases)) in fns.into_iter().enumerate() {
        made.fns.push(f);
        made.cases.extend(cases.into_iter().map(|(args, gives)| (i, args, gives, "")));
    }
    let (mut lir, ends) = made.finish();
    let field =
        |name: &str, ty: LTy, check: DTy| Field { name: name.into(), ty, check, default: None, labels: Vec::new() };
    let number = |name: &str| field(name, LTy::Int, DTy::Int);
    let of = DTy::Option(Box::new(DTy::Named(LINK)));
    let next = field("next", LTy::option(LTy::Named(LINK)), of);
    let record = |name: &str, recursive, fields| {
        let def = TypeDef::Record { fields };
        TypeDecl { info: info(name), builtin: false, recursive, layout: None, view_of: None, sentence: None, def }
    };
    lir.types.push(record("Point", false, vec![number("x"), number("y")]));
    lir.types.push(record("Link", true, vec![number("value"), next]));
    (lir, ends)
}
