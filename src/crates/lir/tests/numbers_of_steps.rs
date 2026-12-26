//! A call of somebody outside is known by its number among the steps of the try, and the check refuses a program in which
//! that may be another in the next one (`check/src/repeat/`). So it has to count what the LIR makes a step of: here both
//! count the steps of every task of the corpus.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_ir::RuleKind;
use spec_lang_lir::node::{Expr, ExprKind, Place, PlaceStep, Stmt, StmtKind};
use spec_lang_lir::{Lir, walk};
use std::collections::BTreeMap;
use std::path::Path;

/// How many steps `e` takes; `None` where that hangs on a choice, or on how often a loop goes round.
fn of(e: &Expr) -> Option<u32> {
    match &e.kind {
        ExprKind::Step { call: x, .. } | ExprKind::Await { start: x, .. } => Some(1 + inside(x)?),
        // The steps of each branch have numbers of their own.
        ExprKind::All { .. } | ExprKind::Race { .. } => Some(1),
        // A rule is in a `Step`: this is a task whose steps are of this run, below one number.
        ExprKind::CallRule { .. } => Some(1 + inside(e)?),
        ExprKind::If { cond, then, els } => Some(of(cond)? + either([of(then)?, of(els)?])?),
        ExprKind::Match { scrutinee, arms } => {
            let arms: Option<Vec<u32>> = arms.iter().map(|a| of(&a.value)).collect();
            Some(of(scrutinee)? + either(arms?)?)
        }
        ExprKind::Logic { left, right, .. } | ExprKind::Else { value: left, fallback: right, .. } => {
            (of(right)? == 0).then_some(of(left)?)
        }
        ExprKind::Block(b) => of_all(&b.stmts),
        ExprKind::Lambda(_) => {
            let mut steps = 0;
            walk::exprs(e, &mut |x| {
                steps += u32::from(matches!(x.kind, ExprKind::Step { .. } | ExprKind::Await { .. }))
            });
            (steps == 0).then_some(0)
        }
        _ => inside(e),
    }
}

fn inside(e: &Expr) -> Option<u32> {
    let mut sum = Some(0);
    walk::operands(e, &mut |x| sum = sum.and_then(|n| Some(n + of(x)?)));
    sum
}

fn either(arms: impl IntoIterator<Item = u32>) -> Option<u32> {
    let mut arms = arms.into_iter();
    let first = arms.next().unwrap_or(0);
    arms.all(|n| n == first).then_some(first)
}

/// Of the arms of a choice those count that go on behind it, or all where none does.
fn arms<'a>(arms: impl Iterator<Item = &'a [Stmt]>) -> Option<u32> {
    let (end, on): (Vec<&[Stmt]>, Vec<&[Stmt]>) = arms.partition(|b| walk::diverges(b));
    let counted: Option<Vec<u32>> = if on.is_empty() { end } else { on }.into_iter().map(of_all).collect();
    either(counted?)
}

fn of_all(stmts: &[Stmt]) -> Option<u32> {
    stmts.iter().try_fold(0, |n, s| Some(n + of_stmt(s)?))
}

fn of_stmt(s: &Stmt) -> Option<u32> {
    match &s.kind {
        StmtKind::If { cond, then, els } => {
            let els = els.as_ref().map_or(&[][..], |b| &b.stmts);
            Some(of(cond)? + arms([&then.stmts, els].into_iter())?)
        }
        StmtKind::Match { scrutinee, arms: of_match } => {
            Some(of(scrutinee)? + arms(of_match.iter().map(|a| &a.body.stmts[..]))?)
        }
        StmtKind::For { iter: before, body, .. } => (of_all(&body.stmts)? == 0).then_some(of(before)?),
        StmtKind::While { cond, body } => (of_all(&body.stmts)? + of(cond)? == 0).then_some(0),
        StmtKind::Let { value: x, .. } | StmtKind::Expr(x) | StmtKind::Return(Some(x)) | StmtKind::Assert(x) => of(x),
        StmtKind::Assign { place, value } => Some(of(value)? + of_keys(place)?),
        StmtKind::Mutate { place, args, .. } => args.iter().try_fold(of_keys(place)?, |n, x| Some(n + of(x)?)),
        // Only in a test, and no task is one.
        StmtKind::Return(None) | StmtKind::Expect { .. } => Some(0),
    }
}

/// `log[now()]`: what a place is looked up by may take steps too.
fn of_keys(place: &Place) -> Option<u32> {
    place.path.iter().try_fold(0, |n, step| match step {
        PlaceStep::MapKey(key) | PlaceStep::ListIndex(key) | PlaceStep::ArrayIndex(key) => Some(n + of(key)?),
        PlaceStep::Field { .. } => Some(n),
    })
}

/// How many steps each task takes, by its name.
fn in_the_lir(lir: &Lir) -> BTreeMap<String, Option<u32>> {
    let tasks = lir.rules.iter().filter(|r| r.kind == RuleKind::Task);
    let count = |r: &spec_lang_lir::Rule| {
        let guards = r.guards.iter().try_fold(0, |n, g| Some(n + of(&g.cond)?))?;
        Some(guards + r.body.expr().map_or(Some(0), of)?)
    };
    tasks.map(|r| (r.info.qualified.clone(), count(r))).collect()
}

/// What the corpus has no task for.
const MORE: &str = r#"
use http;

const SHOP: Url = url"https://shop.example/";

state until: Map[Int, Time];
state seen: Set[Int];

rule wait_for(n: Int) = {
  until[n] = now() + 1h;
  seen.insert(n);
}

@guard(n in until and now() < until[n] else TooLate)
task a_guard_is_no_step(n: Int) = {
  wait_for(n);
}

@retry(3, on: Unreachable)
task looks_at_the_clock_in_what_it_sets(n: Int) = {
  var at = 0ms;
  var all: List[Time] = [];
  var by: Map[Time, Int] = Map();
  at = now();
  all.push(now());
  by[now()] = n;
  if all.size + by.size > 9 or at > 9999h { return; }
  http.call(SHOP, body: "{n}");
}

task calls_one_with_a_guard(n: Int) = {
  if n in seen or now() > 1h { return; }
  a_guard_is_no_step(n);
  wait_for(n);
}
"#;

/// How many tasks both have counted, and where they differ.
fn compared(name: &str, prog: spec_lang_ir::Program) -> (usize, Vec<String>) {
    let program = spec_lang_check::check(prog).unwrap();
    let Ok(lir) = spec_lang_lir::lower(&program) else { return (0, Vec::new()) };
    let made = in_the_lir(&lir);
    let counted = spec_lang_check::steps_of_tasks(&program.prog, &program.typed);
    let both: Vec<_> = counted.iter().filter_map(|(task, n)| Some((task, n, made.get(task)?))).collect();
    let differ = both.iter().filter(|(_, counted, made)| counted != made);
    let say = |(task, counted, made): &(&String, &Option<u32>, &Option<u32>)| {
        format!("{name}: {task} takes {made:?} steps, and the check counts {counted:?}")
    };
    (both.len(), differ.map(say).collect())
}

#[test]
fn the_check_counts_the_steps_that_the_lir_makes() {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let text = spec_lang_ir::load_sources(vec![("m".into(), "m.slg".into(), MORE.into())]);
    let (mut seen, mut wrong) = compared("m.slg", text.unwrap_or_else(|f| panic!("{}", f.render())));
    // `http.call` is one too.
    assert_eq!(seen, 4);
    for dir in std::fs::read_dir(corpus).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_dir()) {
        let prog = spec_lang_ir::load_project(&dir).unwrap_or_else(|f| panic!("{}", f.render()));
        let (n, differ) = compared(&dir.display().to_string(), prog);
        seen += n;
        wrong.extend(differ);
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(seen > 100, "only {seen} tasks: is src/corpus there?");
}
