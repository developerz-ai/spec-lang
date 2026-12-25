//! Tasks: steps, what a run keeps, and what may come between two of its steps. One test per sentence of the card and
//! doc 30.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_engine::display::show;
use spec_lang_engine::{Env, Halt, Interp, Outcome, Value, World};
use spec_lang_ir::{RuleId, load_sources};
use spec_lang_types::Checked;
use spec_lang_world::choice::Picks;
use spec_lang_world::rng::Rng;
use std::collections::BTreeSet;

const S: i128 = 1_000_000_000;

fn program(src: &str) -> Checked {
    match load_sources(vec![("m".into(), "m.slg".into(), src.into())]) {
        Ok(p) => Checked::typed(p).unwrap(),
        Err(f) => panic!("{}", f.render()),
    }
}

fn rule(p: &Checked, name: &str) -> RuleId {
    RuleId(p.prog.rules.iter().position(|r| r.info.name == name).unwrap() as u32)
}

fn state(it: &Interp<'_>, name: &str) -> String {
    let i = it.prog.states.iter().position(|s| s.info.name == name).unwrap();
    show(it.prog, &it.world.states[i])
}

/// `name(args)` from outside; of a task, its start.
fn step(p: &Checked, it: &mut Interp<'_>, name: &str, args: &[i128]) -> Outcome {
    it.step(rule(p, name), args.iter().map(|n| Value::Int(*n)).collect()).unwrap()
}

/// `name(args)` as a test calls it.
fn call(p: &Checked, it: &mut Interp<'_>, name: &str, args: &[i128]) -> Result<Value, String> {
    match it.rule_called(rule(p, name), &[], args.iter().map(|n| Some(Value::Int(*n))).collect()) {
        Ok(v) => Ok(v),
        Err(Halt::Fail(f)) => Err(f.name.to_string()),
        Err(h) => panic!("{h:?}"),
    }
}

fn settle(it: &mut Interp<'_>) {
    while it.run_ready(0).unwrap() {}
}

fn run(it: &mut Interp<'_>, test: usize) {
    let mut env = Env::default();
    for s in &it.prog.tests[test].body.stmts {
        it.exec(&mut env, s).unwrap();
    }
}

fn in_steps(it: &mut Interp<'_>) {
    it.machine.policy.steps = true;
}

/// What `name` is at the end of every order in which what waits may go on, from the world `it` is at.
fn every_order(it: &mut Interp<'_>, name: &str) -> BTreeSet<String> {
    let mut ends = BTreeSet::new();
    let mut todo: Vec<World> = vec![it.world.clone()];
    while let Some(world) = todo.pop() {
        it.world = world.clone();
        if it.waiting() == 0 {
            ends.insert(state(it, name));
        }
        for n in 0..it.waiting() {
            it.world = world.clone();
            assert!(it.run_ready(n).unwrap());
            todo.push(it.world.clone());
        }
    }
    ends
}

fn set(all: &[&str]) -> BTreeSet<String> {
    all.iter().map(|s| (*s).to_string()).collect()
}

const WALK: &str = "
state log: List[Text]; state n: Int = 0;
rule say(what: Int) -> Int = { log.push(\"{what}\"); n = n + 1; return n; }
rule bad() = { log.push(\"never\"); fail Bad; }
task walk(k: Int) -> Int = { let a = say(k); let seen = n; let b = say(k + 1); return seen * 100 + a * 10 + b; }
task breaks(k: Int) = { say(k); bad(); say(k + 1); }
rule begin(k: Int) = { walk.start(k); log.push(\"begun\"); }
rule begin_and_fail(k: Int) = { walk.start(k); fail Never; }
";

#[test]
fn a_run_makes_one_new_step_a_turn_and_does_none_twice() {
    let p = program(WALK);
    let mut it = Interp::new(&p).unwrap();
    in_steps(&mut it);
    it.machine.log = Some(Vec::new());
    step(&p, &mut it, "walk", &[1]);
    assert_eq!((state(&it, "log").as_str(), it.waiting()), ("[]", 1), "a start does nothing yet");
    assert!(it.run_ready(0).unwrap());
    assert_eq!((state(&it, "log").as_str(), it.waiting()), (r#"["1"]"#, 1));
    // The last step and the end are one turn: nothing new comes after it.
    assert!(it.run_ready(0).unwrap());
    assert_eq!((state(&it, "log").as_str(), it.waiting()), (r#"["1", "2"]"#, 0));
    let steps: Vec<String> = it.machine.log.take().unwrap().iter().map(|s| show(&p.prog, &s.reply)).collect();
    assert_eq!(steps, ["Ok(1)", "Ok(2)", "Ok(112)"], "two rules and the task itself");
}

#[test]
fn a_state_read_before_a_step_keeps_its_value() {
    let p = program(WALK);
    let mut it = Interp::new(&p).unwrap();
    in_steps(&mut it);
    it.machine.log = Some(Vec::new());
    step(&p, &mut it, "walk", &[1]);
    it.run_ready(0).unwrap();
    // `seen` was read in the turn of the first step. What others write since does not change it.
    step(&p, &mut it, "say", &[9]);
    it.run_ready(0).unwrap();
    let last = it.machine.log.take().unwrap().pop().unwrap();
    assert_eq!(show(&p.prog, &last.reply), "Ok(113)");
}

#[test]
fn steps_of_two_runs_come_in_any_order() {
    let p = program(WALK);
    let mut it = Interp::new(&p).unwrap();
    in_steps(&mut it);
    step(&p, &mut it, "walk", &[1]);
    step(&p, &mut it, "walk", &[5]);
    let all = every_order(&mut it, "log");
    let want = [
        r#"["1", "2", "5", "6"]"#,
        r#"["1", "5", "2", "6"]"#,
        r#"["1", "5", "6", "2"]"#,
        r#"["5", "1", "2", "6"]"#,
        r#"["5", "1", "6", "2"]"#,
        r#"["5", "6", "1", "2"]"#,
    ];
    assert_eq!(all, set(&want));
}

#[test]
fn a_failed_step_ends_the_attempt_and_undoes_only_itself() {
    let p = program(WALK);
    let mut it = Interp::new(&p).unwrap();
    assert_eq!(call(&p, &mut it, "breaks", &[1]), Err("Bad".into()));
    assert_eq!(state(&it, "log"), r#"["1"]"#);
    // Started, nobody hears of it but the list of the dead.
    assert!(matches!(step(&p, &mut it, "breaks", &[3]), Outcome::Ok(Value::Unit)));
    settle(&mut it);
    assert_eq!(state(&it, "log"), r#"["1", "3"]"#);
    let dead: Vec<(u32, &str, i128)> =
        it.world.flight.dead.values().map(|d| (d.attempt, d.error.name.as_ref(), d.at)).collect();
    assert_eq!(dead, [(1, "Bad", 0)]);
    assert!(it.world.flight.runs.is_empty(), "without a key nothing stays of a run");
}

#[test]
fn a_failure_that_the_body_takes_is_no_end_and_is_not_asked_for_again() {
    let p = program(&format!("{WALK} task tries() = {{ let r = try_call(bad()); if r.is(Err(_)) {{ say(7); }} }}"));
    let mut it = Interp::new(&p).unwrap();
    in_steps(&mut it);
    it.machine.log = Some(Vec::new());
    step(&p, &mut it, "tries", &[]);
    assert!(it.run_ready(0).unwrap() && it.run_ready(0).unwrap() && !it.run_ready(0).unwrap());
    let ran: Vec<Option<RuleId>> = it.machine.log.take().unwrap().iter().map(|r| r.event.rule()).collect();
    assert_eq!(ran, ["bad", "say", "tries"].map(|name| Some(rule(&p, name))));
    assert_eq!((state(&it, "log").as_str(), it.world.flight.dead.len()), (r#"["7"]"#, 0));
}

#[test]
fn a_start_is_a_part_of_the_commit_it_stands_in() {
    let p = program(WALK);
    let mut it = Interp::new(&p).unwrap();
    step(&p, &mut it, "begin", &[1]);
    assert_eq!((state(&it, "log").as_str(), it.waiting()), (r#"["begun"]"#, 1));
    settle(&mut it);
    assert_eq!(state(&it, "log"), r#"["begun", "1", "2"]"#);
    assert!(matches!(step(&p, &mut it, "begin_and_fail", &[1]), Outcome::Refused(f) if f.name == "Never"));
    assert_eq!((it.waiting(), it.world.flight.drawn.starts), (0, 1));
}

const KEYED: &str = "
state log: List[Text];
rule say(k: Int) = { log.push(\"{k}\"); }
rule check(k: Int, ok: Int) = { if log.size < ok { fail Early; } }
@idempotent(k)
task once(k: Int, ok: Int) -> Int = { say(k); check(k, ok: ok); return log.size; }
rule twice(k: Int) = { once.start(k, ok: 0); once.start(k, ok: 0); }
rule reuses(k: Int) = { say(k); once.start(k, ok: 1); once.start(k, ok: 2); }
";

#[test]
fn a_key_is_one_run_while_it_lives_and_one_reply_after() {
    let p = program(KEYED);
    let mut it = Interp::new(&p).unwrap();
    step(&p, &mut it, "twice", &[4]);
    step(&p, &mut it, "once", &[4, 0]);
    assert_eq!(it.waiting(), 1, "three starts, one run");
    assert!(matches!(step(&p, &mut it, "once", &[4, 1]), Outcome::Refused(f) if f.name == "KeyReused"));
    settle(&mut it);
    assert_eq!(state(&it, "log"), r#"["4"]"#);
    step(&p, &mut it, "say", &[8]);
    assert_eq!(call(&p, &mut it, "once", &[4, 0]).map(|v| show(&p.prog, &v)), Ok("1".into()));
    step(&p, &mut it, "once", &[4, 0]);
    assert_eq!((state(&it, "log").as_str(), it.waiting()), (r#"["4", "8"]"#, 0));
    // The start of a reused key fails, and with it the rule it stands in.
    assert!(matches!(step(&p, &mut it, "reuses", &[5]), Outcome::Refused(f) if f.name == "KeyReused"));
    assert_eq!((state(&it, "log").as_str(), it.waiting()), (r#"["4", "8"]"#, 0));
}

/// The run it stands in says so when it ends. From outside it is a step, for nothing else would show it.
#[test]
fn a_start_that_a_run_is_refused_is_no_step() {
    let p = program(&format!("{KEYED} task again(k: Int) = {{ once.start(k, ok: 1); once.start(k, ok: 2); }}"));
    let mut it = Interp::new(&p).unwrap();
    in_steps(&mut it);
    it.machine.log = Some(Vec::new());
    step(&p, &mut it, "again", &[5]);
    assert!(matches!(step(&p, &mut it, "once", &[6, 1]), Outcome::Ok(_)));
    assert!(matches!(step(&p, &mut it, "once", &[6, 2]), Outcome::Refused(_)));
    settle(&mut it);
    let log = it.machine.log.take().unwrap();
    let of = |name: &str| -> Vec<String> {
        let ran = log.iter().filter(|r| r.event.rule() == Some(rule(&p, name)));
        ran.map(|r| show(&p.prog, &r.reply)).collect()
    };
    assert_eq!(of("again"), ["Err(fail KeyReused)"]);
    assert_eq!(of("once").iter().filter(|r| r.contains("KeyReused")).count(), 1);
}

#[test]
fn a_run_that_failed_may_run_again_with_its_key_and_leaves_the_dead() {
    let p = program(KEYED);
    let mut it = Interp::new(&p).unwrap();
    step(&p, &mut it, "once", &[4, 2]);
    settle(&mut it);
    assert_eq!((state(&it, "log").as_str(), it.world.flight.dead.len()), (r#"["4"]"#, 1));
    assert_eq!(call(&p, &mut it, "once", &[4, 2]).map(|v| show(&p.prog, &v)), Ok("2".into()));
    assert!(it.world.flight.dead.is_empty());
}

const RETRY: &str = "
state tries: Int = 0; state log: List[Text];
rule mark(n: Int) = { tries = tries + 1; log.push(\"{n}\"); }
rule check(n: Int) = { if tries < n { fail Early; } if n < 0 { fail Late; } }
rule give_up(n: Int) = { log.push(\"gave up {n}\"); }
@assume(\"counted\") @retry(3, on: Early, backoff: 2s, exhausted: give_up)
task patient(n: Int) = { mark(n); check(n); }
@assume(\"counted\") @retry(4)
task at_once(n: Int) = { mark(n); check(n); }
@assume(\"counted\") @retry(6, backoff: exponential)
task doubles(n: Int) = { mark(n); check(n); }
@assume(\"counted\") @retry(140, backoff: exponential)
task for_hours(n: Int) = { mark(n); check(n); }
@assume(\"counted\") @retry(2, on: Late, exhausted: give_up) @retry(3, on: Early)
task two(n: Int) = { mark(n); check(n); }
rule begin_all() = { patient.start(99); doubles.start(99); }
";

#[test]
fn it_is_tried_again_after_its_backoff_and_not_before() {
    let p = program(RETRY);
    let mut it = Interp::new(&p).unwrap();
    step(&p, &mut it, "patient", &[2]);
    settle(&mut it);
    assert_eq!((state(&it, "tries").as_str(), it.waiting()), ("1", 0), "it sleeps");
    it.advance(2 * S - 1).unwrap();
    assert_eq!(state(&it, "tries"), "1");
    it.advance(1).unwrap();
    assert_eq!((state(&it, "tries").as_str(), it.world.flight.runs.len()), ("2", 0));
    assert!(it.world.flight.dead.is_empty());
}

#[test]
fn after_the_last_try_the_rule_it_names_runs_once() {
    let p = program(RETRY);
    let mut it = Interp::new(&p).unwrap();
    step(&p, &mut it, "patient", &[9]);
    settle(&mut it);
    it.advance(100 * S).unwrap();
    assert_eq!(state(&it, "log"), r#"["9", "9", "9", "gave up 9"]"#);
    let dead = &it.world.flight.dead;
    assert_eq!(dead.values().map(|d| (d.attempt, d.at)).collect::<Vec<_>>(), [(3, 4 * S)]);
}

#[test]
fn the_first_clause_for_the_error_counts() {
    let p = program(RETRY);
    let mut it = Interp::new(&p).unwrap();
    // `Early`, three tries; that clause names no rule, so the first that names one is taken.
    step(&p, &mut it, "two", &[9]);
    settle(&mut it);
    assert_eq!(state(&it, "log"), r#"["9", "9", "9", "gave up 9"]"#);
    // `Late`, two.
    step(&p, &mut it, "two", &[-1]);
    settle(&mut it);
    assert_eq!(state(&it, "tries"), "5");
    // An error that no clause is for ends it at once.
    step(&p, &mut it, "patient", &[-1]);
    settle(&mut it);
    assert_eq!((state(&it, "tries").as_str(), it.world.flight.dead.len()), ("6", 3));
}

#[test]
fn without_a_backoff_it_goes_on_at_once_and_exponential_doubles() {
    let p = program(RETRY);
    let mut it = Interp::new(&p).unwrap();
    step(&p, &mut it, "at_once", &[9]);
    settle(&mut it);
    assert_eq!((state(&it, "tries").as_str(), it.world.now), ("4", 0));
    let mut it = Interp::new(&p).unwrap();
    step(&p, &mut it, "doubles", &[9]);
    settle(&mut it);
    let mut woken = Vec::new();
    while let Some(due) = it.due().unwrap().first() {
        woken.push(due.at / S);
        assert!(it.run_due(0).unwrap());
        settle(&mut it);
    }
    assert_eq!(woken, [1, 3, 7, 15, 31]);
}

#[test]
fn it_never_waits_more_than_an_hour() {
    let p = program(RETRY);
    let mut it = Interp::new(&p).unwrap();
    step(&p, &mut it, "for_hours", &[999]);
    settle(&mut it);
    let mut waits = Vec::new();
    while let Some(due) = it.due().unwrap().first() {
        waits.push((due.at - it.world.now) / S);
        assert!(it.run_due(0).unwrap());
        settle(&mut it);
    }
    let (doubled, longest) = waits.split_at(12);
    assert_eq!(doubled, [1, 2, 4, 8, 16, 32, 64, 128, 256, 512, 1024, 2048]);
    assert_eq!(longest, [3600; 127]);
}

#[test]
fn a_call_in_a_test_is_one_try_and_leaves_no_dead() {
    let p = program(RETRY);
    let mut it = Interp::new(&p).unwrap();
    assert_eq!(call(&p, &mut it, "patient", &[9]), Err("Early".into()));
    assert_eq!((state(&it, "log").as_str(), it.world.flight.dead.len()), (r#"["9"]"#, 0));
    assert!(it.due().unwrap().is_empty());
}

#[test]
fn a_drain_moves_the_clock_to_each_that_wakes() {
    let p = program(&format!("{RETRY} test t = {{ tasks.drain(); }}"));
    let mut it = Interp::new(&p).unwrap();
    step(&p, &mut it, "begin_all", &[]);
    run(&mut it, 0);
    // `patient` ends at 4 s, `doubles` at 31 s.
    assert_eq!((it.world.now, it.world.flight.dead.len()), (31 * S, 2));
}

const BLOCKS: &str = "
state log: List[Text];
rule say(what: Int) -> Int = { log.push(\"{what}\"); return what; }
rule bad(what: Int) -> Int = { log.push(\"never\"); fail Bad; }
rule worse(what: Int) -> Int = { log.push(\"never\"); fail Worse; }
task two(n: Int) -> Int = { say(n); return say(n + 1); }
task bad_late(n: Int) -> Int = { say(n); return bad(n); }
task both() = { let r = all(a: two(1), b: say(5)); say(r.a * 10 + r.b); }
task one_fails() = { all(two(1), bad(0)); say(9); }
task two_fail() = { all(bad_late(1), worse(0)); }
task first() = { say(race(two(1), say(5)) * 10); }
task first_that_ends_well() = { say(race(bad(0), two(1))); }
task all_lose() = { race(bad_late(1), worse(0)); }
";

/// The end of `task` in each order that `picks` draws: the log, and how it ended.
fn ends(p: &Checked, task: &str) -> BTreeSet<String> {
    let one = |seed| {
        let mut it = Interp::new(p).unwrap();
        it.machine.picks = Picks::Drawn(Rng::new(seed));
        let gave = call(p, &mut it, task, &[]).map(|_| "ok".to_string()).unwrap_or_else(|e| e);
        format!("{} {gave}", state(&it, "log"))
    };
    (0..200).map(one).collect()
}

#[test]
fn all_waits_for_all_and_gives_what_each_gave() {
    let p = program(BLOCKS);
    let want = [r#"["1", "2", "5", "25"] ok"#, r#"["1", "5", "2", "25"] ok"#, r#"["5", "1", "2", "25"] ok"#];
    assert_eq!(ends(&p, "both"), set(&want));
}

#[test]
fn when_one_of_all_fails_the_others_stop_at_their_next_step() {
    let p = program(BLOCKS);
    assert_eq!(ends(&p, "one_fails"), set(&["[] Bad", r#"["1"] Bad"#, r#"["1", "2"] Bad"#]));
    // Nothing goes on after a failure, so only one of them can fail.
    assert_eq!(ends(&p, "two_fail"), set(&["[] Worse", r#"["1"] Worse"#, r#"["1"] Bad"#]));
}

#[test]
fn a_race_gives_the_first_that_ends_well() {
    let p = program(BLOCKS);
    let want = [r#"["1", "2", "20"] ok"#, r#"["5", "50"] ok"#, r#"["1", "5", "50"] ok"#];
    assert_eq!(ends(&p, "first"), set(&want));
    assert_eq!(ends(&p, "first_that_ends_well"), set(&[r#"["1", "2", "2"] ok"#]));
    // All lost: the failure of the first in the source, whichever came first.
    assert_eq!(ends(&p, "all_lose"), set(&[r#"["1"] Bad"#]));
}

#[test]
fn a_block_goes_on_one_step_a_turn_too() {
    let p = program(BLOCKS);
    let mut it = Interp::new(&p).unwrap();
    in_steps(&mut it);
    step(&p, &mut it, "both", &[]);
    for log in [r#"["1"]"#, r#"["1", "2"]"#, r#"["1", "2", "5"]"#, r#"["1", "2", "5", "25"]"#] {
        assert_eq!(it.waiting(), 1);
        it.run_ready(0).unwrap();
        assert_eq!(state(&it, "log"), log);
    }
    assert_eq!(it.waiting(), 0);
}

#[test]
fn a_guard_of_a_task_is_asked_once_for_each_attempt() {
    let p = program(
        "state open: Bool = true; state log: List[Text];
        rule shut() = { open = false; } rule say(n: Int) = { log.push(\"{n}\"); }
        @guard(open else Shut) task work() = { say(1); shut(); say(2); }",
    );
    let mut it = Interp::new(&p).unwrap();
    assert_eq!(call(&p, &mut it, "work", &[]), Ok(Value::Unit));
    assert_eq!(state(&it, "log"), r#"["1", "2"]"#);
    assert_eq!(call(&p, &mut it, "work", &[]), Err("Shut".into()));
    // A run goes through its body again for each step, and the guard is behind it.
    let mut it = Interp::new(&p).unwrap();
    in_steps(&mut it);
    step(&p, &mut it, "work", &[]);
    settle(&mut it);
    assert_eq!(state(&it, "log"), r#"["1", "2"]"#);
}

#[test]
fn a_step_that_was_cut_off_is_done_again_and_a_done_one_is_not() {
    // The process stops in the first call to the outside; what was written down before it stays.
    let p = program(WALK);
    let mut it = Interp::new(&p).unwrap();
    in_steps(&mut it);
    step(&p, &mut it, "walk", &[1]);
    it.run_ready(0).unwrap();
    it.crash().unwrap();
    it.run_ready(0).unwrap();
    assert_eq!((state(&it, "log").as_str(), it.waiting()), (r#"["1", "2"]"#, 0));
}

const LIMITS: &str = "
state log: List[Int];
rule mark(k: Int) = { log.push(k); }
@assume(\"counted\") @retry(2, backoff: 10s) @within(5s, over: refuse)
task refused(k: Int) = { mark(k); mark(k + 1); }
@within(5s, over: stop) task stopped(k: Int) = { mark(k); mark(k + 1); }
task timed() = { race(one(1), one(2), timeout(5s)); mark(9); }
task one(k: Int) = { mark(k); mark(k + 10); }
";

/// `rest` passes between the two steps of an attempt.
fn two_steps(it: &mut Interp<'_>, rest: i128) {
    assert!(it.run_ready(0).unwrap());
    it.advance(rest).unwrap();
    assert!(it.run_ready(0).unwrap());
}

#[test]
fn a_limit_is_asked_before_a_new_step_and_begins_again_with_each_attempt() {
    let p = program(LIMITS);
    let mut it = Interp::new(&p).unwrap();
    in_steps(&mut it);
    step(&p, &mut it, "refused", &[1]);
    // It waited an hour for its first turn, and that does not count.
    it.advance(3600 * S).unwrap();
    two_steps(&mut it, 5 * S + 1);
    assert_eq!((state(&it, "log").as_str(), it.waiting()), ("[1]", 0), "a nanosecond over");
    let due = it.due().unwrap().first().unwrap().at;
    assert_eq!(due, 3615 * S + 1, "`Overrun` is tried again as any failure is");
    assert!(it.run_due(0).unwrap() && it.run_ready(0).unwrap());
    assert_eq!(state(&it, "log"), "[1, 1]");
    it.world.now += 5 * S;
    it.run_ready(0).unwrap();
    assert_eq!(
        (state(&it, "log").as_str(), it.world.flight.dead.len()),
        ("[1, 1, 2]", 0),
        "at the limit it is in time"
    );
}

#[test]
fn a_run_that_a_limit_stops_ended_well() {
    let p = program(LIMITS);
    let mut it = Interp::new(&p).unwrap();
    in_steps(&mut it);
    it.machine.log = Some(Vec::new());
    step(&p, &mut it, "stopped", &[1]);
    two_steps(&mut it, 6 * S);
    let last = it.machine.log.take().unwrap().pop().unwrap();
    assert_eq!((last.event.rule(), show(&p.prog, &last.reply)), (Some(rule(&p, "stopped")), "Ok(())".into()));
    assert_eq!((state(&it, "log").as_str(), it.world.flight.dead.len()), ("[1]", 0));
}

#[test]
fn a_timeout_ends_a_race_that_nobody_has_won_and_what_was_done_stays() {
    let p = program(LIMITS);
    let mut it = Interp::new(&p).unwrap();
    in_steps(&mut it);
    for (rest, log, dead) in [(5 * S, "[1]", &["Timeout"][..]), (5 * S - 1, "[1, 11]", &[])] {
        it.world = Interp::new(&p).unwrap().world;
        step(&p, &mut it, "timed", &[]);
        two_steps(&mut it, rest);
        assert_eq!(state(&it, "log"), log);
        assert_eq!(it.world.flight.dead.values().map(|d| &*d.error.name).collect::<Vec<_>>(), dead);
    }
}

#[test]
fn what_cannot_fail_is_never_lost() {
    let p = program(
        "handler post { @fails(Lost) task send(n: Int); task tell(n: Int); }
        handler PretendPost(got: mut List[Int] = []) = { post.send(n) -> got.push(n); post.tell(n) -> got.push(n); }
        state told: Int = 0; rule note() = { told = told + 1; }
        task both() = { post.tell(1); note(); post.send(2); note(); }
        test t = { net.drop(1); }",
    );
    let mut it = Interp::new(&p).unwrap();
    run(&mut it, 0);
    assert_eq!(call(&p, &mut it, "both", &[]).map(drop), Err("Lost".into()));
    assert_eq!(state(&it, "told"), "1", "the first call waits for no answer that could be lost");
}
