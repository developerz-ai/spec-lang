//! The analysis is right when no run finds a number outside of its interval. So the tests put each interval into the
//! program itself, as a hole that is reached outside of it, and run: every program of the corpus, and drawn ones that are
//! made to break it.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use super::known::{Interval, Known, int_op};
use super::run;
use crate::build::*;
use crate::eval::value::Value;
use crate::eval::{Halt, Machine, run_all};
use crate::facts::drawn::{Draw, corpus, ends, runs};
use crate::node::*;
use crate::{LTy, Lir, Prim, walk};

const OUTSIDE: &str = "outside";

/// Makes every `Int` of the program look at its own interval. How many of them have one.
fn watch(lir: &mut Lir) -> usize {
    let mut found = Vec::new();
    run(lir, Some(&mut |_, i| found.push(i)));
    let count = found.iter().filter(|i| **i != Interval::ALL).count();
    let mut found = found.into_iter().enumerate();
    // The same walk meets the same expressions, whatever it knows of them.
    run(
        lir,
        Some(&mut |e, _| {
            let (n, i) = found.next().unwrap();
            if i != Interval::ALL {
                let value = std::mem::replace(e, int(0, LTy::Int));
                *e = looked_at(value, i, &format!("seen{n}"));
            }
        }),
    );
    assert!(found.next().is_none());
    count
}

/// `{ let seen = e; if not (lo <= seen <= hi) { ?outside } return seen; }`.
fn looked_at(e: Expr, i: Interval, name: &str) -> Expr {
    let seen = || local(name, LTy::Int);
    let compare = |op, n| (op, vec![seen(), int(n, LTy::Int)]);
    let [least, most] = [compare(Prim::IntGe, i.lo), compare(Prim::IntLe, i.hi)].map(|(op, a)| prim(op, a, LTy::Bool));
    let both = node(ExprKind::Logic { op: Logic::And, left: Box::new(least), right: Box::new(most) }, LTy::Bool);
    let hole = stmt(StmtKind::Expr(node(ExprKind::Hole(OUTSIDE.into()), LTy::Never)));
    let then = Block { stmts: vec![hole], ty: LTy::Unit, span: e.span };
    let keep = StmtKind::Let { name: name.into(), mutable: false, ty: LTy::Int, check: None, value: e };
    let when = StmtKind::If { cond: prim(Prim::Not, vec![both], LTy::Bool), then, els: None };
    block(vec![stmt(keep), stmt(when), stmt(StmtKind::Return(Some(seen())))], LTy::Int)
}

/// Operations whose result is an `Int`, and those of them that fit.
fn arithmetic(lir: &Lir) -> (usize, usize) {
    let (mut all, mut fit) = (0, 0);
    walk::program_exprs(lir, &mut |e| {
        if let ExprKind::Prim { op: Prim::IntAdd | Prim::IntSub | Prim::IntMul | Prim::IntNeg, fits, .. } = &e.kind {
            all += 1;
            fit += usize::from(*fits);
        }
    });
    (all, fit)
}

/// The programs of the corpus end as they do without the holes.
#[test]
fn no_run_of_the_corpus_finds_a_number_outside_of_its_interval() {
    let (mut programs, mut known, mut all, mut fit) = (0, 0, 0, 0);
    for (name, mut lir) in corpus() {
        let plain = ends(run_all(&lir, runs()));
        let (n, m) = arithmetic(&lir);
        (all, fit) = (all + n, fit + m);
        known += watch(&mut lir);
        assert_eq!(ends(run_all(&lir, runs())), plain, "{name}");
        programs += 1;
    }
    println!("{programs} programs: {known} intervals; {fit} of {all} operations fit");
    assert!(programs >= 38 && known > 1_000 && fit > 100, "{programs} programs, {known} intervals, {fit} of {all} fit");
}

#[test]
fn no_run_of_a_drawn_program_finds_a_number_outside_of_its_interval() {
    let (mut ended, mut stopped, mut known, mut fit) = (0, 0, 0, 0);
    for seed in 0..1_000 {
        let mut lir = Draw::program(seed);
        super::mark(&mut lir);
        fit += arithmetic(&lir).1;
        known += watch(&mut lir);
        let Ok(mut m) = Machine::new(&lir) else { panic!("{seed}: no machine") };
        for end in Draw::run(&mut m, seed) {
            assert_ne!(end, Err("F-BLOCKED"), "{seed}: a number is outside of its interval");
            *(if end.is_ok() { &mut ended } else { &mut stopped }) += 1;
        }
    }
    println!("{ended} ended, {stopped} stopped; {known} intervals, {fit} operations fit");
    assert!(ended > 2_500 && known > 50_000 && fit > 5_000, "{ended} ended, {stopped} stopped, {known}, {fit}");
}

// ---- the operations ----

/// Every result of small intervals is inside what is said, and at the ends of 128 bits `fits` is right both ways.
#[test]
fn an_operation_gives_what_its_interval_says() {
    let ops = [
        Prim::IntAdd,
        Prim::IntSub,
        Prim::IntMul,
        Prim::IntNeg,
        Prim::IntAbs,
        Prim::IntMin,
        Prim::IntMax,
        Prim::IntMod,
        Prim::IntPow,
        Prim::IntBand,
        Prim::IntBor,
        Prim::IntBxor,
        Prim::IntShl,
        Prim::IntShr,
    ];
    let small: Vec<Interval> = (-4..=4).flat_map(|lo| (lo..=4).filter_map(move |hi| Interval::of(lo, hi))).collect();
    let ends = [(i128::MIN, i128::MIN + 2), (i128::MAX - 2, i128::MAX), (-1, 1), (0, 1), (1 << 126, 1 << 126)];
    let ends: Vec<Interval> = ends.iter().filter_map(|(lo, hi)| Interval::of(*lo, *hi)).collect();
    let lir = lir(Vec::new(), Vec::new());
    let Ok(mut m) = Machine::new(&lir) else { panic!("no machine") };
    let span = int(0, LTy::Int).span;
    let (mut fit, mut not) = (0, 0);
    for op in ops {
        let one = matches!(op, Prim::IntNeg | Prim::IntAbs);
        let too_big = if op == Prim::IntAbs { "E-TYPE-MISMATCH" } else { "E-RUNTIME" };
        for all in [&small, &ends] {
            for (a, b) in all.iter().flat_map(|a| all.iter().map(move |b| (*a, *b))) {
                let (said, fits) = int_op(op, &[Known::Int(a), Known::Int(b)]).unwrap();
                let mut overflows = false;
                for (x, y) in (a.lo..=a.hi).flat_map(|x| (b.lo..=b.hi).map(move |y| (x, y))) {
                    let args = if one { vec![Value::Int(x)] } else { vec![Value::Int(x), Value::Int(y)] };
                    match m.apply_prim(op, args, span) {
                        Ok(Value::Int(n)) => assert!(said.lo <= n && n <= said.hi, "{op:?} {x} {y}: {n} in {said:?}"),
                        Err(Halt::Fatal(d)) => overflows |= d.code == too_big,
                        _ => {}
                    }
                }
                assert!(!(fits && overflows), "{op:?} of {a:?} and {b:?} does not fit");
                *(if fits { &mut fit } else { &mut not }) += 1;
            }
        }
    }
    assert!(fit > 10_000 && not > 100, "{fit} fit, {not} do not");
}
