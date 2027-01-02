//! The clock and what falls due by it. One test per sentence of the card and of the LIR's README, "Time".

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_engine::display::show;
use spec_lang_engine::machine::clock::Waits;
use spec_lang_engine::machine::policy::{Policy, Timers};
use spec_lang_engine::{Env, Halt, Interp};
use spec_lang_ir::{RuleId, load_sources};
use spec_lang_types::Checked;
use spec_lang_world::Rng;
use spec_lang_world::choice::Picks;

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

/// The steps of a test, one after the other.
fn run(it: &mut Interp<'_>, test: usize) {
    let mut env = Env::default();
    for s in &it.prog.tests[test].body.stmts {
        it.exec(&mut env, s).unwrap();
    }
}

/// As in a trace: every timer fires, one at a time, and what is due together in any order.
fn as_in_a_trace(it: &mut Interp<'_>) {
    it.machine.policy = Policy { again: true, ties: true, ..Policy::default() };
    it.machine.log = Some(Vec::new());
}

const TWO: &str = "
state log: List[Text];
@on(every(4s)) rule first() = { log.push(\"first {now()}\"); }
@on(every(2s)) rule second() = { log.push(\"second {now()}\"); }
rule say() = { log.push(\"said {now()}\"); }
";

#[test]
fn what_is_due_happens_in_time_order_the_end_included() {
    let p = program(TWO);
    let mut it = Interp::new(&p).unwrap();
    it.advance(2 * S - 1).unwrap();
    assert_eq!(state(&it, "log"), "[]");
    it.advance(1).unwrap();
    assert_eq!(state(&it, "log"), r#"["second 2s"]"#);
    it.advance(0).unwrap();
    it.advance(S).unwrap();
    assert_eq!((state(&it, "log").as_str(), it.world.now), (r#"["second 2s"]"#, 3 * S));
}

#[test]
fn at_one_time_a_test_goes_by_the_order_of_the_source() {
    let p = program(TWO);
    let mut it = Interp::new(&p).unwrap();
    it.advance(4 * S).unwrap();
    assert_eq!(state(&it, "log"), r#"["second 2s", "first 4s", "second 4s"]"#);
    // Also where a seed decides the order of all else.
    for seed in 0..8 {
        let mut it = Interp::new(&p).unwrap();
        it.machine.picks = Picks::Drawn(Rng::new(seed));
        it.advance(4 * S).unwrap();
        assert_eq!(state(&it, "log"), r#"["second 2s", "first 4s", "second 4s"]"#);
    }
    // Of one rule, its triggers as they stand.
    let p = program("state n: Int = 0; @on(every(2s)) @on(every(1s)) rule up() = { n = n + 1; }");
    let mut it = Interp::new(&p).unwrap();
    it.advance(2 * S).unwrap();
    assert_eq!(state(&it, "n"), "3");
}

#[test]
fn in_a_trace_either_comes_first_and_a_call_comes_between() {
    let p = program(TWO);
    for n in [0, 1] {
        let mut it = Interp::new(&p).unwrap();
        as_in_a_trace(&mut it);
        assert!(it.run_due(0).unwrap(), "the one at 2s");
        assert_eq!(it.due().unwrap().iter().map(|d| d.at).collect::<Vec<_>>(), [4 * S, 4 * S]);
        assert!(!it.run_due(2).unwrap());
        assert!(it.run_due(n).unwrap());
        it.step(rule(&p, "say"), Vec::new()).unwrap();
        // The other one is still due, now.
        assert_eq!(it.due().unwrap().iter().map(|d| d.at).collect::<Vec<_>>(), [4 * S]);
        assert!(it.run_due(0).unwrap());
        let names = ["first", "second"];
        let want = format!(r#"["second 2s", "{} 4s", "said 4s", "{} 4s"]"#, names[n], names[1 - n]);
        assert_eq!(state(&it, "log"), want);
        let tie = &it.machine.ties[0];
        let [first, other] = [n, 1 - n].map(|n| Waits::Timer(rule(&p, names[n]), 0));
        assert_eq!((tie.at, &tie.first), (4 * S, &first));
        assert_eq!((tie.others.as_slice(), it.machine.ties.len()), (&[other][..], 1));
    }
}

#[test]
fn at_jumps_and_what_it_jumped_over_is_gone() {
    let p = program(&format!("{TWO} test t = {{ clock.advance(2s); clock.at(9s); }} test back = {{ clock.at(0s); }}"));
    let mut it = Interp::new(&p).unwrap();
    run(&mut it, 0);
    assert_eq!((state(&it, "log").as_str(), it.world.now), (r#"["second 2s"]"#, 9 * S));
    assert_eq!(it.due().unwrap().iter().map(|d| d.at).collect::<Vec<_>>(), [10 * S]);
    run(&mut it, 1);
    assert_eq!(it.due().unwrap().iter().map(|d| d.at).collect::<Vec<_>>(), [2 * S]);
}

#[test]
fn a_rule_that_refuses_is_called_again_at_its_next_time() {
    let p = program(
        "state n: Int = 0;
        @on(every(2s)) @guard(now() != 4s else Busy) rule up() = { n = n + 1; }",
    );
    let mut it = Interp::new(&p).unwrap();
    it.advance(4 * S).unwrap();
    assert_eq!((state(&it, "n").as_str(), it.machine.refused.len()), ("1", 1));
    assert_eq!(it.machine.refused[0].1.name, "Busy");
    it.advance(2 * S).unwrap();
    assert_eq!(state(&it, "n"), "2");
}

#[test]
fn what_it_causes_is_done_before_the_next_thing_falls_due() {
    let p = program(
        "event beat(at: Time); state log: List[Text];
        @on(every(1s)) rule ring() = { beat.emit(now()); }
        @on(beat) rule hear(at: Time) = { log.push(\"heard {at} at {now()}\"); }
        @on(every(1s)) rule late() = { log.push(\"late {now()}\"); }",
    );
    let mut it = Interp::new(&p).unwrap();
    it.advance(2 * S).unwrap();
    assert_eq!(state(&it, "log"), r#"["heard 1s at 1s", "late 1s", "heard 2s at 2s", "late 2s"]"#);
    // One thing alone settles nothing.
    let mut it = Interp::new(&p).unwrap();
    as_in_a_trace(&mut it);
    assert!(it.run_due(0).unwrap());
    assert_eq!((state(&it, "log").as_str(), it.waiting(), it.repeatable()), ("[]", 1, 0));
    // What an advance delivers may come once more, as any delivery.
    let mut it = Interp::new(&p).unwrap();
    as_in_a_trace(&mut it);
    it.advance(S).unwrap();
    assert_eq!((it.waiting(), it.repeatable()), (0, 1));
}

#[test]
fn a_timer_is_a_part_of_the_world() {
    let p = program(TWO);
    let mut it = Interp::new(&p).unwrap();
    it.advance(3 * S).unwrap();
    let world = it.world.clone();
    let mut ends = Vec::new();
    for _ in 0..2 {
        it.world = world.clone();
        it.advance(S).unwrap();
        ends.push(state(&it, "log"));
    }
    assert_eq!(ends, [r#"["second 2s", "first 4s", "second 4s"]"#; 2]);
}

#[test]
fn a_timer_that_does_nothing_is_no_step() {
    let p = program(
        "state n: Int = 0;
        @on(every(1s)) @guard(now() != 2s else Busy) rule look() = { if now() == 3s { n = 1; } }",
    );
    let mut it = Interp::new(&p).unwrap();
    as_in_a_trace(&mut it);
    it.advance(5 * S).unwrap();
    let log = it.machine.log.take().unwrap();
    assert_eq!(log.iter().map(|r| r.at).collect::<Vec<_>>(), [2 * S, 3 * S], "the refusal and the write");
}

#[test]
fn a_timer_that_only_makes_others_run_is_a_step() {
    let p = program(
        "event rang(by: Int); event unheard(by: Int); state n: Int = 0;
        @on(every(1s)) rule ring() = { rang.emit(1); }
        @on(every(1s)) rule to_nobody() = { unheard.emit(1); }
        @on(rang) rule hear() = { n = n + 1; }",
    );
    let mut it = Interp::new(&p).unwrap();
    as_in_a_trace(&mut it);
    it.advance(2 * S).unwrap();
    let ran = it.machine.log.take().unwrap().iter().map(|r| r.event.rule()).collect::<Vec<_>>();
    let (ring, hear) = (Some(rule(&p, "ring")), Some(rule(&p, "hear")));
    assert_eq!(ran, [ring, hear, ring, hear], "what nobody hears changes nothing");

    // Also when one that rang before still waits for the same listener.
    let mut it = Interp::new(&p).unwrap();
    as_in_a_trace(&mut it);
    it.step(rule(&p, "ring"), Vec::new()).unwrap();
    it.advance(S).unwrap();
    let rings = it.machine.log.take().unwrap().iter().filter(|r| r.event.rule() == ring).count();
    assert_eq!(rings, 2);
}

/// A start makes a run, unless one lives under its key or is done.
#[test]
fn a_timer_that_starts_a_run_is_a_step_and_one_that_joins_it_is_none() {
    let p = program(
        "state n: Int = 0;
        rule up() = { n = n + 1; }
        @idempotent(k) task once(k: Int) = { up(); }
        @on(every(1s)) rule starts() = { once.start(1); }",
    );
    let mut it = Interp::new(&p).unwrap();
    as_in_a_trace(&mut it);
    it.advance(3 * S).unwrap();
    let ran = it.machine.log.take().unwrap().iter().map(|r| r.event.rule()).collect::<Vec<_>>();
    assert_eq!(ran.iter().filter(|r| **r == Some(rule(&p, "starts"))).count(), 1);
}

#[test]
fn only_the_timers_that_are_asked_for_fire() {
    let p = program(TWO);
    let mut it = Interp::new(&p).unwrap();
    it.machine.policy.timers = Timers::Only(vec![rule(&p, "first")]);
    it.advance(4 * S).unwrap();
    assert_eq!(state(&it, "log"), r#"["first 4s"]"#);
}

#[test]
fn a_lost_race_runs_a_timer_again_at_the_same_time() {
    let p = program(&format!("{TWO} test t = {{ store.conflict(1); }}"));
    let mut it = Interp::new(&p).unwrap();
    run(&mut it, 0);
    it.advance(2 * S).unwrap();
    assert_eq!((state(&it, "log").as_str(), it.machine.faults.conflict), (r#"["second 2s"]"#, 0));
}

#[test]
fn a_tick_never_drifts() {
    let p = program("state n: Int = 0; @on(tick(7Hz)) rule up() = { n = n + 1; }");
    let mut it = Interp::new(&p).unwrap();
    for (secs, want) in [(1, "7"), (59, "420"), (3540, "25200")] {
        it.advance(secs * S).unwrap();
        assert_eq!(state(&it, "n"), want);
    }
    // The 25201st: 3600s and a seventh of a second, rounded down.
    assert_eq!(it.due().unwrap()[0].at, 3600 * S + 142_857_142);
}

/// A program may say itself when something is due. A time that is not later would never end.
#[test]
fn a_timer_of_the_program_has_to_go_forward() {
    let of = |next: &str| {
        program(&format!(
            "@allows(on) note odd(d: Time) = next_odd;
            fn next_odd(after: Time, d: Time) -> Time = {next};
            state n: Int = 0; @on(odd(2s)) rule up() = {{ n = n + 1; }}"
        ))
    };
    let p = of("((after + d).div(d * 2, floor) + 1) * (d * 2) - d");
    let mut it = Interp::new(&p).unwrap();
    it.advance(10 * S).unwrap();
    assert_eq!(state(&it, "n"), "3", "at 2s, 6s and 10s");
    let stops = |next: &str| {
        let p = of(next);
        match Interp::new(&p).unwrap().advance(S) {
            Err(Halt::Check(d) | Halt::Fatal(d)) => (d.code, d.message),
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(stops("0s").0, "E-RUNTIME");
    // Two seconds from now, whenever that is asked, is no time at all.
    let what = "`next_odd` gave 2s as the next time after 0s, and 3999999999ns after 1999999999ns";
    assert_eq!(stops("after + d"), ("E-CLAIM-NEXT", what.to_string()));
}

/// It gives the last moment before 4s the right time, and has left out 2s all the same.
#[test]
fn a_timer_of_the_program_leaves_out_no_time() {
    let of = |note: &str, next: &str, end: i128| {
        let p = program(&format!(
            "@allows(on) note odd(d: Time) = next_odd; fn next_odd(after: Time, d: Time) -> Time = {next};
            state n: Int = 0; @on({note}) rule up() = {{ n = n + 1; }}"
        ));
        let mut it = Interp::new(&p).unwrap();
        let ended = it.advance(end);
        match ended {
            Ok(()) => Ok(state(&it, "n")),
            Err(Halt::Check(d) | Halt::Fatal(d)) => Err((d.code, d.message)),
            other => panic!("{other:?}"),
        }
    };
    let forgets = "if after < 1s then 4s else if after < 2s then 2s else (after.div(4s, floor) + 1) * 4s";
    let (code, said) = of("odd(1s)", forgets, 2 * S).unwrap_err();
    assert_eq!(code, "E-CLAIM-NEXT");
    assert!(said.starts_with("`next_odd` gave 4s as the next time after 0s, and 2s after 1"), "{said}");
    // On Tuesdays and on Thursdays at nine: whoever asks before a Tuesday is told of the Thursday.
    let of_day = "(after.div(7d, floor) * 7d)";
    let week = |before: &str| {
        format!(
            "if after - {of_day} < {before} then {of_day} + 1d + 9h \
             else if after - {of_day} < 3d + 9h then {of_day} + 3d + 9h else {of_day} + 7d + 1d + 9h"
        )
    };
    assert_eq!(of("odd(1s)", &week("1d + 9h"), 21 * 24 * 3600 * S), Ok("6".to_string()));
    let forgets = format!("if after - {of_day} < 1d then {of_day} + 3d + 9h else {}", week("1d + 9h"));
    assert_eq!(of("odd(1s)", &forgets, 21 * 24 * 3600 * S).unwrap_err().0, "E-CLAIM-NEXT");
}

#[test]
fn time_stands_still_once_enough_has_fallen_due() {
    let p = program("state n: Int = 0; @on(every(1s)) rule up() = { n = n + 1; }");
    let mut it = Interp::new(&p).unwrap();
    it.machine.policy.most_due = Some(3);
    it.advance(3 * S + 1).unwrap();
    assert_eq!((state(&it, "n").as_str(), it.world.now), ("3", 3 * S), "at the last of three");
    it.advance(9 * S).unwrap();
    assert_eq!((state(&it, "n").as_str(), it.world.now), ("6", 6 * S), "and of three more");
    it.advance(S).unwrap();
    assert_eq!((state(&it, "n").as_str(), it.world.now), ("7", 7 * S));
}
