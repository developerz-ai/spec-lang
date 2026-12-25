//! What follows one call: how much may, who is named when there is no end to it, and that a turn costs the same however
//! many came before it.

#![allow(clippy::panic, clippy::unwrap_used)]

use spec_lang_engine::display::show;
use spec_lang_engine::{Env, Halt, Interp, Value};
use spec_lang_ir::{RuleId, load_sources};
use spec_lang_types::Checked;

fn program(src: &str) -> Checked {
    match load_sources(vec![("m".into(), "m.slg".into(), src.into())]) {
        Ok(p) => Checked::typed(p).unwrap(),
        Err(f) => panic!("{}", f.render()),
    }
}

fn call(it: &mut Interp<'_>, name: &str, args: &[i128]) -> Result<Value, Halt> {
    let rule = RuleId(it.prog.rules.iter().position(|r| r.info.name == name).unwrap() as u32);
    it.rule_called(rule, &[], args.iter().map(|n| Some(Value::Int(*n))).collect())
}

/// The body of the only test.
fn run(it: &mut Interp<'_>) -> Result<(), Halt> {
    let mut env = Env::default();
    it.prog.tests[0].body.stmts.iter().try_for_each(|s| it.exec(&mut env, s).map(drop))
}

/// What the only test of a program without an end says.
fn said(src: &str) -> String {
    let p = program(src);
    match run(&mut Interp::new(&p).unwrap()) {
        Err(Halt::Fatal(d)) if d.code == "E-RUNTIME" => d.message.clone(),
        other => panic!("{other:?}"),
    }
}

fn state(it: &Interp<'_>, name: &str) -> String {
    let i = it.prog.states.iter().position(|s| s.info.name == name).unwrap();
    show(it.prog, &it.world.states[i])
}

const EACH_OTHER: &str = "`m.back` and `m.there` start each other again and again: 100000 turns followed one call";
const ALONE: &str = "`m.there` starts again and again: 100000 turns followed one call";
const DOWN: &str = "@guard(n < 0 else Down) rule reach(n: Int) = {}";

#[test]
fn tasks_that_start_each_other_are_named() {
    let go = "test t = { there.start(1); }";
    let keyed = "@idempotent(n) task there(n: Int) = { back.start(n - 1); }
        @idempotent(n) task back(n: Int) = { there.start(n - 1); }";
    assert_eq!(said(&format!("{keyed} {go}")), EACH_OTHER);
    // Each waits for the end of the other, so none of these runs ever ends.
    let waits = "@idempotent(n) task there(n: Int) = { back(n - 1); }
        @idempotent(n) task back(n: Int) = { there(n - 1); }";
    assert_eq!(said(&format!("{waits} {go}")), EACH_OTHER);
    assert_eq!(said(&format!("{waits} test t = {{ there(1); }}")), EACH_OTHER, "called and not started");
    let through_a_rule = "@idempotent(n) task there(n: Int) = { on(n - 1); } rule on(n: Int) = { there.start(n); }";
    assert_eq!(said(&format!("{through_a_rule} {go}")), ALONE);
    let itself = "@idempotent(n) task there(n: Int) = { there(n - 1); }";
    assert_eq!(said(&format!("{itself} {go}")), ALONE);
}

#[test]
fn listeners_are_named_and_who_only_listens_is_not() {
    let play = "event ping(); event pong(); state heard: Int = 0;
        rule serve() = { ping.emit(); }
        @on(ping) rule there() = { pong.emit(); }
        @on(pong) rule back() = { ping.emit(); }
        @on(ping) rule hears() = { heard = heard + 1; }
        test t = { serve(); }";
    assert_eq!(said(play), EACH_OTHER);
    // Each ball becomes two, so half of the turns are still to come when it stops.
    let twice = "event ping(); rule serve() = { ping.emit(); }
        @on(ping) rule there() = { ping.emit(); } @on(ping) rule back() = { ping.emit(); }
        test t = { serve(); }";
    assert_eq!(said(twice), EACH_OTHER);
}

#[test]
fn a_try_after_the_other_is_no_way_out() {
    let now = "@retry(1_000_000_000, on: Down) task there() = { reach(1); } test t = { there.start(); }";
    assert_eq!(said(&format!("{DOWN} {now}")), ALONE);
    let later = "@retry(1_000_000_000, on: Down, backoff: 1s) task there() = { reach(1); }
        test t = { there.start(); tasks.drain(); }";
    assert_eq!(said(&format!("{DOWN} {later}")), ALONE);
}

#[test]
fn time_that_passes_while_a_call_waits_ends_no_circle() {
    let next = "rule back(n: Int) = { there.start(n + 1); }
        @retry(2, on: Down, backoff: 1s, exhausted: back) task there(n: Int) = { reach(n); }";
    assert_eq!(said(&format!("{DOWN} {next} test t = {{ there.start(1); tasks.drain(); }}")), EACH_OTHER);
    let waits = "@idempotent(n) @retry(2, on: Down, backoff: 1s) task there(n: Int) = { reach(n) else back(n); }
        @idempotent(n) task back(n: Int) = { race(there(n + 1), timeout(1s)) else (); there(n + 1); }";
    assert_eq!(said(&format!("{DOWN} {waits} test t = {{ there(1); }}")), EACH_OTHER);
}

#[test]
fn what_falls_due_in_an_advance_begins_a_new_count() {
    // An app does it for as long as it lives, and a test for as long as it says.
    let p = program(
        "state times: Int = 0;
        rule wake() = { times = times + 1; there.start(); }
        rule reach() = { fail Down; }
        @retry(2, on: Down, backoff: 1s, exhausted: wake) task there() = { reach(); }
        test t = { there.start(); clock.advance(60_000s); }",
    );
    let mut it = Interp::new(&p).unwrap();
    run(&mut it).unwrap();
    assert_eq!(state(&it, "times"), "60000", "two tries, a call and a start each");
}

#[test]
fn a_timer_that_rings_while_a_call_waits_is_not_what_the_call_causes() {
    let p = program(
        "event rang(); state times: Int = 0;
        @on(every(1s)) rule ring() = { rang.emit(); }
        @on(rang) rule counts() = { times = times + 1; }
        @idempotent(0) task sleeps() = { race(never(), timeout(120_000s)) else (); }
        @idempotent(0) @retry(9, on: Down, backoff: 1_000_000s) task never() = { reach(); }
        rule reach() = { fail Down; }
        test t = { sleeps(); }",
    );
    let mut it = Interp::new(&p).unwrap();
    run(&mut it).unwrap();
    assert_eq!(state(&it, "times"), "120000");
}

/// Each waits for the next, the first for all of them, and every key is known afterwards.
const CHAIN: &str = "state sum: Int = 0; rule add(n: Int) = { sum = sum + n; }
    @idempotent(n) task down(n: Int) = { if n > 0 { down(n - 1); } add(n); }";

#[test]
fn twice_as_many_runs_take_twice_the_steps() {
    let p = program(CHAIN);
    let steps = |n: i128| {
        let mut it = Interp::new(&p).unwrap();
        call(&mut it, "down", &[n]).unwrap();
        assert_eq!(state(&it, "sum"), (n * (n + 1) / 2).to_string());
        it.steps_taken()
    };
    let (once, twice) = (steps(1_000), steps(2_000));
    assert!(twice <= 2 * once, "{once}, then {twice}");
}

#[test]
fn many_runs_that_wait_for_each_other_end() {
    // Where a start or an end looks at every run, these are minutes.
    let p = program(CHAIN);
    let mut it = Interp::new(&p).unwrap();
    call(&mut it, "down", &[30_000]).unwrap();
    assert_eq!((state(&it, "sum").as_str(), it.world.flight.runs.len()), ("450015000", 30_001));
    assert_eq!((it.waiting(), it.world.flight.runs.live()), (0, 0));
}
