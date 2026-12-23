//! `Id.fresh()` draws what an independent model says (`lir/vectors/model.py`), and what a failed rule drew is drawn again.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_engine::{Halt, Interp, Value};
use spec_lang_ir::{RuleId, load_sources};
use spec_lang_types::Checked;

const DECLS: &str = "rule one() -> Id[Thing] = Id.fresh();\n\
    rule none_left() = { let a: Id[Thing] = Id.fresh(); fail No; }";

/// The seed of the test `each_is_its_own` in `lir/vectors/world/chance.slg`, as far as an id reads it.
const SEED: u64 = 4_274_220_287;

fn program() -> Checked {
    let loaded = load_sources(vec![("m".into(), "m.slg".into(), DECLS.into())]);
    Checked::typed(loaded.unwrap_or_else(|f| panic!("{}", f.render()))).unwrap()
}

fn one(it: &mut Interp<'_>) -> i128 {
    match it.call_rule(RuleId(0), &[], Vec::new()) {
        Ok(Value::Id(n)) => n,
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_ids_are_those_of_the_model() {
    let p = program();
    let mut it = Interp::new(&p).unwrap();
    it.seed(SEED);
    let drawn: Vec<i128> = (0..4).map(|_| one(&mut it)).collect();
    assert_eq!(drawn, [5_644_215_119, 7_284_746_654, 4_630_310_893, 6_270_842_428]);
}

/// More of the seed than its low half changes no id, and a new seed starts no id again.
#[test]
fn a_seed_starts_no_id_again() {
    let p = program();
    let mut it = Interp::new(&p).unwrap();
    it.seed(SEED + (7 << 32));
    assert_eq!(one(&mut it), 5_644_215_119);
    it.seed(SEED);
    assert_eq!(one(&mut it), 7_284_746_654);
}

#[test]
fn a_failed_rule_gives_its_id_back() {
    let p = program();
    let mut it = Interp::new(&p).unwrap();
    it.seed(SEED);
    assert!(matches!(it.call_rule(RuleId(1), &[], Vec::new()), Err(Halt::Fail(f)) if f.name == "No"));
    assert_eq!(one(&mut it), 5_644_215_119);
}
