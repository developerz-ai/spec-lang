//! Certificates for obligations of real laws: the rules are enough for them,
//! and not enough for the same obligations with a mistake.
#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

mod common;

use spec_lang_proof::{Budget, check};

#[test]
fn the_laws_have_certificates() {
    for law in common::laws::all() {
        let used =
            check(&law.problem, &law.cert, Budget::default()).unwrap_or_else(|why| panic!("{}: {why}", law.name));
        println!("{}: {} steps, {} terms, {used:?}", law.name, law.cert.steps.len(), law.cert.terms.len());
        // What the wrong twin lacks, the proof leaned on.
        for (n, (right, wrong)) in law.problem.hyps.iter().zip(&law.wrong.hyps).enumerate() {
            assert!(right == wrong || used.hyps.contains(&(n as u32)), "{}: hypothesis {n} is not used", law.name);
        }
    }
}

#[test]
fn the_wrong_twins_are_wrong_and_the_laws_are_not() {
    for law in common::laws::all() {
        let (bank, model) = (&law.wrong.bank, &law.refuted_by);
        // What a read of an absent key gives is the seed's choice: one that refutes is enough.
        let refutes = |problem: &spec_lang_proof::Problem| {
            (0..8).any(|seed| {
                let model = common::model::Model { seed, ..model.clone() };
                problem.hyps.iter().all(|&h| model.holds(bank, h)) && !model.holds(bank, problem.goal)
            })
        };
        assert!(refutes(&law.wrong), "{}: the values do not refute the wrong twin", law.name);
        assert!(!refutes(&law.problem), "{}: the values refute the law", law.name);
        assert!(check(&law.wrong, &law.cert, Budget::default()).is_err(), "{}: accepted with the mistake", law.name);
    }
}
