//! Events: who hears one, when, in which order and how often. One test per sentence of the card and doc 30.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_engine::display::show;
use spec_lang_engine::{Halt, Interp, Outcome, Value, World};
use spec_lang_ir::{RuleId, load_sources};
use spec_lang_types::Checked;
use std::collections::BTreeSet;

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

fn step(p: &Checked, it: &mut Interp<'_>, name: &str, args: &[i128]) -> Outcome {
    it.step(rule(p, name), args.iter().map(|n| Value::Int(*n)).collect()).unwrap()
}

/// What `name` is in every world that some order of the deliveries leads to, from the world `it` is at.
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

const HEARD: &str = "
event said(n: Int);
state heard: List[Text];
state done: Int = 0;
rule say(n: Int) = { said.emit(n); done = done + 1; }
rule say_both(a: Int, b: Int) = { said.emit(a); said.emit(b); done = done + 1; }
rule say_and_fail(n: Int) = { said.emit(n); fail Late; }
rule say_or(n: Int) = { say_and_fail(n) else say(n + 1); }
@on(said) rule left(n: Int) = { heard.push(\"left {n} {done}\"); }
";

#[test]
fn a_listener_runs_after_the_commit_and_sees_all_of_it() {
    let p = program(HEARD);
    let mut it = Interp::new(&p).unwrap();
    assert!(matches!(step(&p, &mut it, "say", &[1]), Outcome::Ok(Value::Unit)));
    assert_eq!((state(&it, "heard").as_str(), it.waiting()), ("[]", 1));
    assert!(it.run_ready(0).unwrap());
    // `done` was written after the `emit`.
    assert_eq!((state(&it, "heard").as_str(), it.waiting()), (r#"["left 1 1"]"#, 0));
    assert!(!it.run_ready(0).unwrap());
}

#[test]
fn a_failed_rule_leaves_no_delivery_behind() {
    let p = program(HEARD);
    let mut it = Interp::new(&p).unwrap();
    assert!(matches!(step(&p, &mut it, "say_and_fail", &[1]), Outcome::Refused(f) if f.name == "Late"));
    assert_eq!((it.waiting(), it.world.flight.commits), (0, 0));
    // The failure of the inner call is handled: only what it emitted is gone.
    step(&p, &mut it, "say_or", &[1]);
    assert_eq!(every_order(&mut it, "heard"), BTreeSet::from([r#"["left 2 1"]"#.to_string()]));
}

#[test]
fn what_one_commit_emits_reaches_a_listener_in_order() {
    let p = program(HEARD);
    let mut it = Interp::new(&p).unwrap();
    step(&p, &mut it, "say_both", &[1, 2]);
    assert_eq!(it.waiting(), 1, "the second waits for the first");
    assert_eq!(every_order(&mut it, "heard"), BTreeSet::from([r#"["left 1 1", "left 2 1"]"#.to_string()]));
}

#[test]
fn commits_and_listeners_overtake_each_other() {
    let p = program(HEARD);
    let mut it = Interp::new(&p).unwrap();
    step(&p, &mut it, "say", &[1]);
    step(&p, &mut it, "say", &[2]);
    let ends = [r#"["left 1 2", "left 2 2"]"#, r#"["left 2 2", "left 1 2"]"#];
    assert_eq!(every_order(&mut it, "heard"), ends.map(String::from).into());

    // Two listeners, two events of one commit: each hears 1 before 2, and that is all: 4! / (2! * 2!) orders.
    let p = program(&format!("{HEARD} @on(said) rule right(n: Int) = {{ heard.push(\"right {{n}}\"); }}"));
    let mut it = Interp::new(&p).unwrap();
    step(&p, &mut it, "say_both", &[1, 2]);
    assert_eq!(every_order(&mut it, "heard").len(), 6);
}

#[test]
fn a_listener_commits_alone_and_its_refusal_is_not_tried_again() {
    let p = program(
        "event said(n: Int);
        state heard: Map[Text, Int];
        rule say(n: Int) = { said.emit(n); }
        @on(said) rule keeps(n: Int) = { heard[\"kept\"] = n; }
        @on(said) @guard(n > 1 else Small) rule refuses(n: Int) = { heard[\"refused\"] = n; fail Never; }",
    );
    let mut it = Interp::new(&p).unwrap();
    step(&p, &mut it, "say", &[1]);
    step(&p, &mut it, "say", &[2]);
    while it.run_ready(0).unwrap() {}
    assert_eq!(state(&it, "heard"), r#"Map("kept" -> 2)"#);
    // Nobody waits for the reply, so the engine keeps it for whoever asks why.
    let refused: Vec<&str> = it.machine.refused.iter().map(|(_, f)| f.name.as_str()).collect();
    assert_eq!(refused, ["Small", "Never"]);
    assert_eq!(it.waiting(), 0);
}

#[test]
fn a_listener_takes_parameters_by_name_and_its_own_defaults() {
    let p = program(
        "event moved(from: Int, to: Int = 7, by: Text = \"-\");
        state seen: List[Text];
        rule move() = { moved.emit(1); moved.emit(1, by: \"b\"); }
        @on(moved) rule keep(by: Text, to: Int, far: Int = to * 2) = { seen.push(\"{by} {to} {far}\"); }",
    );
    let mut it = Interp::new(&p).unwrap();
    step(&p, &mut it, "move", &[]);
    assert_eq!(every_order(&mut it, "seen"), BTreeSet::from([r#"["- 7 14", "b 7 14"]"#.to_string()]));
}

#[test]
fn an_argument_is_held_to_its_type_where_it_is_emitted() {
    let p = program(
        "type Small = Int where self < 10;
        event said(n: Small);
        rule say(n: Int) = { said.emit(n); }
        @on(said) rule hear(n: Int) = { }",
    );
    let mut it = Interp::new(&p).unwrap();
    assert!(matches!(it.step(rule(&p, "say"), vec![Value::Int(10)]), Err(Halt::Fatal(d)) if d.code == "E-CLAIM"));
    assert_eq!(it.waiting(), 0);
}

#[test]
fn a_delivery_comes_again_only_when_asked_and_not_after_the_next_of_its_lane() {
    let p = program(HEARD);
    let mut it = Interp::new(&p).unwrap();
    step(&p, &mut it, "say_both", &[1, 2]);
    it.run_ready(0).unwrap();
    assert_eq!(it.repeatable(), 0, "a test delivers once");

    let mut it = Interp::new(&p).unwrap();
    it.machine.policy.again = true;
    step(&p, &mut it, "say_both", &[1, 2]);
    it.run_ready(0).unwrap();
    assert_eq!(it.repeatable(), 1);
    it.run_ready(0).unwrap();
    // 1 no longer comes: 2 would be followed by what was emitted before it.
    assert_eq!(it.repeatable(), 1);
    assert!(it.run_again(0).unwrap());
    assert_eq!(state(&it, "heard"), r#"["left 1 1", "left 2 1", "left 2 1"]"#);
    // Once more, not for ever.
    assert!(!it.run_again(0).unwrap());
}

#[test]
fn a_stop_in_a_listener_says_which_delivery_ran() {
    let p = program(
        "type Small = Int where self < 10;
        event said(n: Int);
        state last: Small = 0;
        rule say(n: Int) = { said.emit(n); }
        @on(said) rule hear(n: Int) = { last = n; }",
    );
    let mut it = Interp::new(&p).unwrap();
    step(&p, &mut it, "say", &[12]);
    let Err(Halt::Fatal(d)) = it.run_ready(0) else { panic!("a claim broke") };
    assert_eq!(d.code, "E-CLAIM");
    assert!(d.notes.iter().any(|n| n.contains("while running") && n.contains("hear(12)")), "{:?}", d.notes);
}

#[test]
fn the_log_has_each_commit_with_its_defaults_and_its_worlds() {
    let p = program(HEARD);
    let mut it = Interp::new(&p).unwrap();
    it.machine.log = Some(Vec::new());
    step(&p, &mut it, "say_or", &[1]);
    step(&p, &mut it, "say_and_fail", &[5]);
    it.run_ready(0).unwrap();
    let log = it.machine.log.take().unwrap();
    let events: Vec<String> = log.iter().map(|s| spec_lang_engine::display::call(it.prog, &s.event)).collect();
    // `say` and the first `say_and_fail` joined the commit of `say_or`.
    assert_eq!(events, ["m.say_or(1)", "m.say_and_fail(5)", "m.left(2)"]);
    assert_eq!(log[1].before.states, log[1].after.states);
    assert_ne!(log[2].before.states, log[2].after.states);
}
