//! One declaration at a time gives what `run_all` gives, and a broken check
//! gives its counterexample as values that break it again.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_engine::{Interp, Outcome, Value};
use spec_lang_ir::{DeclRef, load_sources};
use spec_lang_testing::{Check, Config, Counterexample, Found, Runner, Since, Start, plan, run_all};
use spec_lang_types::Checked;

const PURSE: &str = "
type Key = 1..=4;
state purse: Map[Key, Int];
@cases(1 -> 2, 2 -> 5)
fn next(n: Int) -> Int = n + 1;
@guard(from in purse and to in purse else NoPurse)
rule move(from: Key, to: Key) = {
  let a = purse[from];
  let b = purse[to];
  purse[from] = a - 1;
  purse[to] = b + 1;
}
law kept(t: Trace[move]) = t.steps.all(it.after.purse.values.sum() == it.before.purse.values.sum());
@given(purse -> Map(1 -> 7))
test start = { assert purse.size == 1; }
test small(n: 0..=99) = { assert n < 10; }
law tiny(n: 0..=99, of: Key) = n < 10 or of == 9;
law listed(xs: List[Int]) = xs.first <= xs.max();
";

fn purse() -> Checked {
    let loaded = load_sources(vec![("m".into(), "m.slg".into(), PURSE.into())]);
    Checked::typed(loaded.unwrap_or_else(|f| panic!("{}", f.render()))).unwrap()
}

/// The counterexample of the one broken check of `name`.
fn broken(p: &Checked, name: &str) -> Counterexample {
    let mut runner = Runner::new(p, Config::default());
    let d = p.prog.find_decl(name).unwrap();
    runner.run(d).pop().unwrap().found.unwrap_or_else(|| panic!("{name} holds")).case
}

#[test]
fn one_declaration_at_a_time_gives_the_same_report() {
    let p = purse();
    let all: Vec<_> = run_all(&p, Config::default()).checks;
    let order = plan(&p.prog);
    assert_eq!(order.len(), 6);
    let mut runner = Runner::new(&p, Config::default());
    // Last first: no result leans on the ones before it.
    let mut apart: Vec<Vec<_>> = order.iter().rev().map(|d| runner.run(*d)).collect();
    apart.reverse();
    let apart: Vec<_> = apart.into_iter().flatten().map(|c| c.check).collect();
    assert_eq!(all.len(), 7);
    for (a, b) in all.iter().zip(&apart) {
        assert_eq!(
            (&a.decl, &a.label, a.status, &a.evidence, &a.diag),
            (&b.decl, &b.label, b.status, &b.evidence, &b.diag)
        );
    }
}

#[test]
fn a_broken_law_gives_the_trace_that_breaks_it() {
    let p = purse();
    let Counterexample::Trace(t) = broken(&p, "kept") else { panic!("a law gives a trace") };
    assert_eq!((t.steps.len(), t.broke_at, t.others.len()), (1, 1, 0));
    // The one way to break it is a move to the same purse.
    let args = &t.steps[0].call().unwrap().args;
    assert_eq!(args[0], args[1]);
    let mut it = Interp::new(&p).unwrap();
    if let Start::Drawn(w) = t.start {
        it.world = w;
    }
    let total = |it: &Interp<'_>| match &it.world.states[0] {
        Value::Map(m) => m.values().map(|v| if let Value::Int(n) = v { *n } else { 0 }).sum::<i128>(),
        _ => panic!("purse is a map"),
    };
    let before = total(&it);
    for e in t.prefix.iter().chain(&t.steps) {
        let e = e.call().unwrap();
        assert!(matches!(it.step(e.rule().unwrap(), e.args.clone()).unwrap(), Outcome::Ok(_)));
    }
    assert_eq!(total(&it), before + 1);
}

#[test]
fn a_broken_property_gives_its_smallest_arguments() {
    let Counterexample::Args(args) = broken(&purse(), "small") else { panic!("a property gives arguments") };
    assert_eq!(args, [Value::Int(10)]);
}

/// A law without a trace is a property in one claim: it gives arguments too, of its smallest failing run.
#[test]
fn a_broken_law_over_values_gives_its_smallest_values() {
    let p = purse();
    let Counterexample::Args(args) = broken(&p, "tiny") else { panic!("a law over values gives values") };
    assert_eq!(args, [Value::Int(10), Value::Int(1)]);
    // A failure is no answer, and no answer is no pass.
    let Counterexample::Args(args) = broken(&p, "listed") else { panic!("a law over values gives values") };
    assert_eq!(args, [Value::list(Vec::new())]);
}

/// What it was broken with is kept as text, and breaks the law again when it is read back.
#[test]
fn the_values_of_a_law_are_read_back() {
    let p = purse();
    let Ok(DeclRef::Law(l)) = p.prog.find_decl("tiny") else { panic!("tiny is a law") };
    let mut runner = Runner::new(&p, Config::default());
    let found = runner.check(Check::Law(l)).found.unwrap();
    let read = Found::read(&p.prog, Check::Law(l), &found.json(&p.prog).unwrap()).unwrap();
    let again = runner.again(Check::Law(l), read, Since::Nothing).unwrap();
    assert_eq!(again.check.diag, runner.check(Check::Law(l)).check.diag);
}

#[test]
fn the_given_world_of_a_test_can_be_entered() {
    let p = purse();
    let Ok(DeclRef::Test(start)) = p.prog.find_decl("start") else { panic!("start is a test") };
    let mut runner = Runner::new(&p, Config::default());
    let it = runner.given(start).unwrap();
    assert_eq!(it.world.states[0], Value::Map(std::rc::Rc::new([(Value::Int(1), Value::Int(7))].into())));
}
