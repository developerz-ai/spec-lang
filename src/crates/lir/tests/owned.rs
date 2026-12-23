//! Values that somebody owns: a ledger for each type, which a trace takes its arguments from.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_ir::{RuleId, StateId};
use spec_lang_lir::eval::value::Value;
use spec_lang_lir::eval::{Config, Halt, Machine, run_all};
use spec_lang_lir::{LTy, Lir, StateRole, lower};

fn lir(src: &str) -> Lir {
    lir_of(vec![("m".into(), "m.slg".into(), src.into())])
}

/// Of modules by name, file and text, through the whole check stage: it is what finds where a value gets and loses its
/// owner.
fn lir_of(modules: Vec<(String, String, String)>) -> Lir {
    let loaded = spec_lang_ir::load_sources(modules).unwrap_or_else(|f| panic!("{}", f.render()));
    let p = spec_lang_check::check(loaded).unwrap_or_else(|f| panic!("{:?}", f.errors));
    lower(&p).unwrap_or_else(|ds| panic!("{ds:?}"))
}

const TICKETS: &str = "type Ticket = Int;
    state next: Int = 0;
    rule issue() -> own Ticket = machine { next = next + 1; return next.div(2, floor); }
    state punched: Int = 0;
    rule punch(t: own Ticket) = machine { punched = punched + t; }
    rule swap(a: own Ticket, b: own Ticket) -> own Ticket = machine { punch(a); return b; }
    ";

/// Each check that did not pass, with what is said of it.
fn red(l: &Lir) -> Vec<String> {
    let ended = run_all(l, Config { jobs: 1, ..Config::default() });
    ended.into_iter().filter_map(|c| Some(format!("{}: {:?}", c.name, c.diag?))).collect()
}

fn rule(l: &Lir, name: &str) -> RuleId {
    RuleId(u32::try_from(l.rules.iter().position(|r| r.info.name == name).unwrap()).unwrap())
}

#[test]
fn each_owned_type_has_a_ledger_behind_the_states() {
    let l = lir(TICKETS);
    let ledger = StateId(2);
    let state = l.state(ledger);
    assert!(matches!(state.role, StateRole::Ledger(t) if l.ty(t).info.name == "Ticket"), "{:?}", state.role);
    assert_eq!((state.info.qualified.as_str(), &state.ty), ("live(m.Ticket)", &LTy::list(LTy::Int)));
    let owned = |name| l.rule(rule(&l, name)).params.iter().map(|p| p.owned).collect::<Vec<_>>();
    assert_eq!((owned("punch"), owned("swap")), (vec![Some(ledger)], vec![Some(ledger); 2]));
}

#[test]
fn a_program_that_owns_nothing_has_no_ledger() {
    let l = lir("state n: Int = 0;\nrule up() = { n = n + 1; }");
    assert!(l.states.iter().all(|s| s.role == StateRole::Program));
}

#[test]
fn a_ledger_holds_what_nobody_has_ended_ascending() {
    let l = lir(TICKETS);
    let mut m = Machine::new(&l).unwrap();
    let mut call = |name, args: &[i128]| {
        let args = args.iter().map(|n| Some(Value::Int(*n))).collect();
        let gave = m.run_rule(rule(&l, name), args);
        (gave, m.world[2].clone())
    };
    let live = |ns: &[i128]| Value::list(ns.iter().map(|n| Value::Int(*n)).collect());
    let mut all = Vec::new();
    for _ in 0..4 {
        all.push(call("issue", &[]).1);
    }
    assert_eq!(all, [live(&[0]), live(&[0, 1]), live(&[0, 1, 1]), live(&[0, 1, 1, 2])]);
    assert_eq!(call("punch", &[1]).1, live(&[0, 1, 2]));
    assert_eq!(call("swap", &[2, 0]).1, live(&[0, 1]));
    // The checker lets no program come here: it stops, which no `else` handles, and changes nothing.
    let (gave, world) = call("punch", &[7]);
    assert!(matches!(&gave, Err(Halt::Fatal(d)) if d.code == "E-CLAIM"), "{gave:?}");
    assert_eq!(world, live(&[0, 1]));
}

/// Whoever compares two worlds compares what is owned in them.
#[test]
fn what_is_owned_is_a_part_of_a_world() {
    let l = lir("type Pass = Int;
        rule give() -> own Pass = machine { return 1; }
        law another(t: Trace[give]) = t.steps.all(s => s.before != s.after);
        law one_more(t: Trace[give]) =
          t.steps.all(s => s.after.live(Pass).size == s.before.live(Pass).size + 1);");
    assert_eq!(red(&l), Vec::<String>::new());
}

/// A trace calls a rule only while somebody owns what it takes, with that, and with one value once.
#[test]
fn a_trace_hands_on_what_is_owned() {
    let theirs = "b.steps.all(s => s.event.is(punch(p)) implies p in s.before.live(Ticket))
          and b.steps.all(s => s.event.is(swap(p, q)) implies
            p in s.before.live(Ticket) and q in s.before.live(Ticket) and s.before.live(Ticket).size >= 2)";
    let laws = format!(
        "law of_an_owner(b: Trace[issue | swap | punch]) = {theirs};
        law of_two_runs(a: Trace[issue | swap | punch], b: Trace[issue | swap | punch]) =
          a.states.first == b.states.first and {theirs};"
    );
    assert_eq!(red(&lir(&format!("{TICKETS}{laws}"))), Vec::<String>::new());
}

/// Of two worlds put together, who owns something in either owns it, and what is equal in both is one.
#[test]
fn two_given_worlds_have_the_owners_of_both() {
    let text = "pub type Pass = Int;
        state given: Int = 0;
        @why(\"for the test\") @uses(given.write)
        pub rule give() -> own Pass = machine { given = given + 1; return given; }
        test one = { give() -> 1; }
        test also_one = { let p = give(); assert p == 1; }";
    let module = |name: &str| (name.to_string(), format!("{name}.slg"), text.to_string());
    let laws = "use a; use b;
        rule wait() = { }
        @given(a.one, b.one, a.also_one)
        law both(t: Trace[wait]) = t.states.all(s => s.live(a.Pass) == [1] and s.live(b.Pass) == [1]);";
    let l = lir_of(vec![module("a"), module("b"), ("m".into(), "m.slg".into(), laws.into())]);
    assert_eq!(red(&l), Vec::<String>::new());
}
