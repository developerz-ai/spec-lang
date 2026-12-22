//! What an app asks of its target (`src/plan.rs`), on the programs of `vectors/world`, which have every form that waits.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_ir::{Level, Over, RuleId, StateId, TypeId};
use spec_lang_lir::manifest::{AppParam, Named};
use spec_lang_lir::plan::{Need, needs, refuse};
use spec_lang_lir::{Body, Lir, Manifest, StateRole, Within, vectors};
use spec_lang_syntax::{FileId, Span};
use spec_lang_wire::Json;

fn world(name: &str) -> Lir {
    let path = format!("{}/vectors/world/{name}.json", env!("CARGO_MANIFEST_DIR"));
    vectors::world(&Json::parse(&std::fs::read_to_string(path).unwrap()).unwrap()).unwrap()
}

fn rule(lir: &Lir, name: &str) -> RuleId {
    RuleId(u32::try_from(lir.rules.iter().position(|r| r.info.name == name).unwrap()).unwrap())
}

/// An app that names these rules, and the states with these numbers.
fn app(lir: &Lir, rules: &[&str], states: &[u32]) -> Manifest {
    let rules = rules.iter().map(|r| Named::Rule(rule(lir, r)));
    let decls = rules.chain(states.iter().map(|s| Named::State(StateId(*s)))).collect();
    Manifest {
        name: "app".into(),
        qualified: "m.app".into(),
        module: "m".into(),
        target: None,
        shape: None,
        notes: Vec::new(),
        params: vec![AppParam { name: "rules".into(), decls }],
        span: Span { file: FileId(0), lo: 0, hi: 0 },
        rules: Vec::new(),
    }
}

/// Each need, with the name of the declaration that asks.
fn asked(lir: &Lir, rules: &[&str], states: &[u32]) -> Vec<(Need, String)> {
    needs(lir, Some(&app(lir, rules, states))).into_iter().map(|a| (a.need, a.decl)).collect()
}

#[test]
fn an_app_asks_for_a_kernel_when_something_of_it_waits() {
    let of = |program: &str, r: &str| {
        let asked = asked(&world(program), &[r], &[]);
        asked.into_iter().map(|(need, decl)| format!("{need:?} {decl}")).collect::<Vec<_>>()
    };
    // A plain rule, though others of its program wait.
    assert_eq!(of("events", "write"), [""; 0]);
    assert_eq!(of("events", "place"), ["Kernel events.place"], "it emits");
    assert_eq!(of("clock", "tell"), ["Kernel clock.tell"], "it reads the clock");
    assert_eq!(of("clock", "slow"), ["Kernel clock.slow"], "a timer calls it");
    assert_eq!(of("tasks", "walk"), ["Kernel tasks.walk"]);
    assert_eq!(of("chance", "roll"), ["Kernel chance.roll"]);
    assert_eq!(
        of("flows", "open"),
        ["Kernel flows.open"],
        "it moves a record that has a deadline, and that begins now"
    );
    // Its replies are kept in a state, as any other value is.
    assert_eq!(of("idempotent", "sum"), [""; 0]);
}

#[test]
fn a_check_asks_for_nothing() {
    let mut lir = world("events");
    lir.rules[0].budget.no_alloc = true;
    assert!(needs(&lir, None).is_empty());
}

#[test]
fn an_app_asks_for_what_its_declarations_say() {
    let mut lir = world("events");
    let (place, reserve) = (rule(&lir, "place"), rule(&lir, "reserve"));
    let body = std::mem::replace(&mut lir.rules[reserve.index()].body, Body::Template);
    let Body::Expr(body) = body else { panic!("no body") };
    lir.rules[reserve.index()].body = Body::Machine(body);
    lir.rules[reserve.index()].budget.no_alloc = true;
    // Asked by a listener, which the app reaches through the queue only.
    let wanted = [(Need::Kernel, "events.place"), (Need::Machine, "events.reserve"), (Need::NoAlloc, "events.reserve")];
    assert_eq!(asked(&lir, &["place"], &[]), wanted.map(|(n, d)| (n, d.to_string())));
    assert_eq!(asked(&lir, &["write"], &[]), []);

    lir = world("tasks");
    let within = Some(Within { limit: 5, per: None, over: Over::Refuse });
    for name in ["tell", "walk"] {
        let r = rule(&lir, name);
        lir.rules[r.index()].budget.within = within;
    }
    assert!(asked(&lir, &["tell"], &[]).contains(&(Need::Within, "tasks.tell".to_string())));
    assert!(asked(&lir, &["walk"], &[]).iter().all(|(n, _)| *n != Need::Within), "that of a task is the kernel's");

    lir = world("events");
    lir.rules[place.index()].info.place = Some("client".into());
    assert!(asked(&lir, &["place"], &[]).iter().any(|(n, _)| *n == Need::Places));
    assert_eq!(asked(&lir, &["write"], &[]), [], "one place, and nobody names it");
}

#[test]
fn an_app_asks_for_what_its_states_are() {
    let of = |change: fn(&mut Lir)| {
        let mut lir = world("events");
        change(&mut lir);
        asked(&lir, &[], &[0]).into_iter().map(|(n, _)| n).collect::<Vec<_>>()
    };
    assert_eq!(of(|_| {}), []);
    assert_eq!(of(|l| l.states[0].role = StateRole::Device), [Need::Machine]);
    assert_eq!(of(|l| l.states[0].role = StateRole::Ledger(TypeId(0))), [Need::Machine]);
    assert_eq!(of(|l| l.states[0].level = Some(Level::Eventual)), [Need::Replicated]);
}

#[test]
fn each_need_that_a_target_does_not_take_is_one_refusal() {
    let lir = world("tasks");
    let asked = needs(&lir, Some(&app(&lir, &["walk", "tell", "once"], &[])));
    assert_eq!(asked.len(), 1);
    assert!(refuse(&asked, "ruby", &[Need::Kernel]).is_ok());
    let refused = refuse(&asked, "ruby", &[Need::Machine]).unwrap_err();
    assert_eq!(refused.len(), 1);
    assert!(refused[0].message.contains("`ruby`"), "{}", refused[0].message);
}
