//! Values beyond `Int` and `Text`: the programs of `spec_lang_lir::values`, printed, end as those say; and what only
//! JavaScript could get wrong.

#![allow(clippy::panic, clippy::expect_used)]

mod support;

use spec_lang_lir::build::{self, block, func, int, local, node, prim, stmt};
use spec_lang_lir::node::{Expr, ExprKind, Part, Place, PlaceRoot, StmtKind};
use spec_lang_lir::program::Func;
use spec_lang_lir::values::{self, End};
use spec_lang_lir::{DTy, LTy, Lir, Prim};
use std::collections::BTreeMap;
use support::{project, script};

const VECTORS: &str = include_str!("../../lir/vectors/values.tsv");

/// Says how each check ends: `pass`, the code it stops with, or what is wrong.
const CHECKS: &str = r#"
import * as rt from "./src/runtime/index.ts";
import { checks, suite } from "./test/checks.ts";
import { Runner } from "./test/support/checks.ts";

const runner = new Runner(suite);

function ended(run: () => string): string {
  try {
    return run();
  } catch (e) {
    return e instanceof rt.Stop ? e.code : String(e);
  }
}

for (const c of checks) console.log(`${c.name}\t${ended(() => c.run(runner))}`);
"#;

/// Says what each function without parameters gives, or the code it stops with.
const CALLS: &str = r#"
import * as rt from "./src/runtime/index.ts";
import * as m from "./src/m.ts";

for (const [name, call] of Object.entries(m)) {
  try {
    console.log(`${name}\t${(call as () => string)()}`);
  } catch (e) {
    if (!(e instanceof rt.Stop)) throw e;
    console.log(`${name}\t${e.code}`);
  }
}
"#;

/// What the script says, by name.
fn said(test: &str, lir: &Lir, text: &str) -> BTreeMap<String, String> {
    let lines = script(&project(test, lir), "ends.ts", text);
    let pair = |l: String| l.split_once('\t').map(|(n, v)| (n.to_string(), v.to_string())).expect("a name and an end");
    lines.into_iter().map(pair).collect()
}

fn end_as_they_say(test: &str, lir: &Lir, ends: &[End<'_>]) {
    let said = said(test, lir, CHECKS);
    assert_eq!(said.len(), ends.len());
    let wrong = ends.iter().filter(|e| said[&e.check] != e.stops.unwrap_or("pass"));
    let wrong: Vec<String> = wrong.map(|e| format!("{}: {}\n    {}", e.check, e.line, said[&e.check])).collect();
    assert!(wrong.is_empty(), "{} of {}:\n{}", wrong.len(), ends.len(), wrong.join("\n"));
}

#[test]
fn every_line_of_the_vectors_holds_of_what_is_printed() {
    let (lir, ends) = values::program(VECTORS).expect("the vectors");
    end_as_they_say("vectors", &lir, &ends);
}

#[test]
fn every_program_made_by_hand_ends_as_it_must() {
    let (lir, ends) = values::declared().expect("the declared types");
    end_as_they_say("declared", &lir, &ends);
    for (test, (lir, ends)) in
        [("named", values::named()), ("arrays", values::arrays()), ("shared-bodies", values::bodies())]
    {
        end_as_they_say(test, &lir, &ends);
    }
}

fn float(x: f64) -> Expr {
    node(ExprKind::Float(spec_lang_ir::num::F64::new(x)), LTy::Float)
}

fn shown(e: Expr) -> Expr {
    node(ExprKind::Interp(vec![Part::Show(e)]), LTy::Text)
}

/// Functions that must give these texts, or stop with these codes.
fn give(test: &str, wanted: Vec<(Expr, &str)>) {
    let name = |i: usize| format!("c{i}");
    let expected: BTreeMap<String, String> =
        wanted.iter().enumerate().map(|(i, (_, gives))| (name(i), gives.to_string())).collect();
    let fns: Vec<Func> = wanted.into_iter().enumerate().map(|(i, (e, _))| func(&name(i), Vec::new(), e)).collect();
    assert_eq!(said(test, &build::lir(fns, Vec::new()), CALLS), expected);
}

/// JavaScript has a zero with a sign, which only a quotient could show; and a calendar goes on before its first year.
#[test]
fn a_zero_has_no_sign_and_a_date_may_lie_before_the_first_year() {
    let two = |op, a, b| prim(op, vec![a, b], LTy::Float);
    let zeros = [
        two(Prim::FloatMul, float(0.0), float(-1.0)),
        prim(Prim::FloatNeg, vec![float(0.0)], LTy::Float),
        two(Prim::FloatDiv, float(0.0), float(-5.0)),
        two(Prim::FloatMin, two(Prim::FloatMul, float(0.0), float(-1.0)), float(0.0)),
    ];
    let mut wanted = Vec::new();
    for zero in zeros {
        wanted.push((shown(zero.clone()), "0.0"));
        wanted.push((shown(prim(Prim::Eq, vec![zero.clone(), float(0.0)], LTy::Bool)), "true"));
        wanted.push((shown(two(Prim::FloatDiv, float(1.0), zero)), "inf"));
    }
    for (days, date) in
        [(-719_468, "date\"0000-03-01\""), (-719_469, "date\"0000-02-29\""), (-719_528, "date\"0000-01-01\"")]
    {
        wanted.push((shown(int(days, LTy::Date)), date));
    }
    give("zeros", wanted);
}

/// What an operation adds to a list of a given size is counted, though every item is fine by itself.
#[test]
fn a_list_of_a_size_stays_one() {
    let ints = || LTy::list(LTy::Int);
    let sized = || DTy::Len { of: Box::new(DTy::List(Box::new(DTy::Int))), lo: 0, hi: 2 };
    let xs = || Place {
        root: PlaceRoot::Local("xs".into()),
        path: Vec::new(),
        ty: ints(),
        check: Some(sized()),
        trusted: false,
        key: None,
        around: Vec::new(),
    };
    let pushes = |n: i128| {
        let empty = node(ExprKind::List(Vec::new()), ints());
        let mut body =
            vec![StmtKind::Let { name: "xs".into(), mutable: true, ty: ints(), check: Some(sized()), value: empty }];
        let push = |k| StmtKind::Mutate { place: xs(), op: Prim::ListPush, args: vec![int(k, LTy::Int)] };
        body.extend((1..=n).map(push));
        body.push(StmtKind::Return(Some(shown(local("xs", ints())))));
        block(body.into_iter().map(stmt).collect(), LTy::Text)
    };
    give("sizes", vec![(pushes(2), "[1, 2]"), (pushes(3), "E-CLAIM")]);
}

/// A shift by a literal is an operator of JavaScript, one by any other number a call of the runtime.
#[test]
fn a_shift_by_a_number_found_at_run_time_is_the_same() {
    let whole = |n| int(n, LTy::Int);
    let shift = |op, a, by, signed: Option<bool>| {
        let bits = signed.map(|s| node(ExprKind::Bool(s), LTy::Bool));
        let args = [whole(a), local("by", LTy::Int), whole(8)].into_iter().chain(bits).collect();
        let by = StmtKind::Let { name: "by".into(), mutable: false, ty: LTy::Int, check: None, value: whole(by) };
        let gives = StmtKind::Return(Some(shown(prim(op, args, LTy::Int))));
        block(vec![stmt(by), stmt(gives)], LTy::Text)
    };
    let (left, right) = (Prim::IntWrapShl, Prim::IntWrapShr);
    let wanted = vec![
        (shift(right, -7, 2, None), "-2"),
        (shift(right, -7, 7, None), "-1"),
        (shift(right, -7, 8, None), "E-CLAIM"),
        (shift(left, 100, 1, Some(true)), "-56"),
        (shift(left, 200, 1, Some(false)), "144"),
        (shift(left, 1, -1, Some(false)), "E-CLAIM"),
    ];
    give("shifts", wanted);
}
