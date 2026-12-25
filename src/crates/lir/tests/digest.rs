//! The LIR's evaluator gives the digest the engine gives, on a check of every kind. What the digests are made of is
//! written out in `testing/tests/digest.rs`; `src/bin/corpus` compares them on every program.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_ir::load_sources;
use spec_lang_lir::eval;
use spec_lang_testing::{Config, run_all};
use spec_lang_types::Checked;

const PROGRAM: &str = include_str!("../../testing/tests/digest.slg");
/// The text of a program of `corpus/`, and its digests.
macro_rules! drawn {
    ($program:literal) => {
        (
            include_str!(concat!("../../../corpus/", $program, "/draws.slg")),
            include_str!(concat!("../../../corpus/", $program, "/digests.tsv")),
        )
    };
}

#[test]
fn both_evaluators_saw_the_same() {
    let program = Checked::typed(load_sources(vec![("m".into(), "m.slg".into(), PROGRAM.into())]).unwrap()).unwrap();
    let lir = spec_lang_lir::lower(&program).unwrap();
    for (digests, jobs) in [(true, 1), (true, 8), (false, 8)] {
        let cfg = Config { digests, jobs, ..Config::default() };
        let engine: Vec<_> = run_all(&program, cfg).checks.iter().map(|c| c.digest).collect();
        let lir: Vec<_> = eval::run_all(&lir, cfg).iter().map(|c| c.digest).collect();
        assert_eq!(engine, lir);
        assert_eq!(engine.iter().flatten().count(), if digests { 11 } else { 0 });
    }
}

/// The digests of `corpus/draws-of-*` come from programs that share no code with either evaluator.
fn agree((program, digests): (&str, &str)) {
    let sources = vec![("draws".into(), "draws.slg".into(), program.into())];
    let program = Checked::typed(load_sources(sources).unwrap()).unwrap();
    let lir = spec_lang_lir::lower(&program).unwrap();
    let seen = eval::run_all(&lir, Config { digests: true, ..Config::default() });
    let lines = lir.checks.iter().zip(&seen);
    let lines = lines.map(|(c, r)| format!("{}\t{}\n", c.decl, r.digest.map_or("none".into(), |d| d.to_string())));
    assert_eq!(lines.collect::<String>(), digests);
}

#[test]
fn a_seed_draws_what_another_program_says() {
    agree(drawn!("draws-of-a-seed"));
}

#[test]
fn so_do_lengths_of_time() {
    agree(drawn!("draws-of-time"));
    agree(drawn!("draws-of-tokens"));
}

#[test]
fn so_do_bytes() {
    agree(drawn!("draws-of-bytes"));
}

#[test]
fn so_do_ids() {
    agree(drawn!("draws-of-ids"));
}

#[test]
fn so_do_addresses() {
    agree(drawn!("draws-of-urls"));
}

#[test]
fn so_do_texts_of_a_pattern() {
    agree(drawn!("draws-of-patterns"));
}

#[test]
fn so_do_values_under_labels() {
    agree(drawn!("draws-of-labels"));
}

#[test]
fn so_does_every_other_number() {
    agree(drawn!("draws-of-numbers"));
}

#[test]
fn so_does_a_close_trace() {
    agree(drawn!("draws-of-close-traces"));
}

#[test]
fn so_does_a_trace_from_a_given() {
    agree(drawn!("draws-from-a-given"));
}

/// The world of a law's `@given` and what a trace from there draws are the same on both: ids, a test behind another item, a
/// second trace, and a row of numbers that is the trace's own or a given one.
#[test]
fn a_given_world_draws_the_same_on_both() {
    let shop = "
        pub type Order(n: Int);
        pub state orders: Map[Id[Order], Order];
        pub rule order(n: 0..=9) = { orders[Id.fresh()] = Order(n); }
        test one = { order(3); }";
    let dice = "
        pub state thrown: List[Int];
        pub rule throw() = { thrown.push(random.int(1..=6)); }
        test two = { throw(); throw(); }";
    let laws = "
        use shop.one;
        use shop.order;
        use shop.orders;
        use dice.throw;
        use dice.thrown;
        use dice.two;
        @given(one, two)
        law both(t: Trace[order | throw]) = t.states.all(w => w.orders.size >= 1 and w.thrown.size >= 2);
        @given(one, two)
        law beside(t: Trace[order | throw], u: Trace[order | throw]) =
            t.states.last.orders.size >= 1 and u.states.last.thrown.size >= 2;
        @given(one, random.seed(7))
        law row(t: Trace[order | throw]) = t.states.all(w => w.thrown.take(8) == [1, 4, 2, 5, 2, 3, 5, 1].take(w.thrown.size));";
    let sources = [("shop", shop), ("dice", dice), ("laws", laws)];
    let sources = sources.map(|(m, text)| (m.into(), format!("{m}.slg"), text.into())).to_vec();
    let program = Checked::typed(load_sources(sources).unwrap_or_else(|e| panic!("{}", e.render()))).unwrap();
    let lir = spec_lang_lir::lower(&program).unwrap_or_else(|d| panic!("{d:?}"));
    let cfg = Config { digests: true, ..Config::default() };
    let engine: Vec<_> = run_all(&program, cfg).checks.iter().map(|c| c.digest).collect();
    let evaluator: Vec<_> = eval::run_all(&lir, cfg).iter().map(|c| c.digest).collect();
    assert!(engine.iter().all(Option::is_some), "{engine:?}");
    assert_eq!(engine, evaluator);
}
