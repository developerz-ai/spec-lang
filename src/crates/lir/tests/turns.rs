//! A run costs the same however many came before it, and a delivery however many wait beside it.
#![allow(clippy::panic, clippy::unwrap_used)]

use spec_lang_lir::eval::Machine;
use spec_lang_lir::eval::value::Value;
use spec_lang_types::Checked;
use spec_lang_world::stack::with_stack;

/// Each waits for the next; all that ended stay in the table, for they have a key.
const CHAIN: &str = "state done: Int = 0;
rule count() = { done = done + 1; }
@idempotent(n)
task down(n: Int) = { if n > 0 { across(n - 1); } count(); }
@idempotent(n)
task across(n: Int) = { if n > 0 { down(n - 1); } count(); }
";

/// One lane behind another, all in one commit.
const CROWD: &str = "state heard: Int = 0;
event rang(n: Int);
event struck(n: Int);
@on(rang)
rule hear(n: Int) = { heard = heard + 1; }
@on(struck)
rule listen(n: Int) = { heard = heard + 1; }
rule ring(n: Int) = { for i in 0..=n { rang.emit(i); } for i in 0..=n { struck.emit(i); } }
";

/// The steps of `rule` with one less than `n`, and of all that follows.
fn steps(source: &str, rule: &str, n: i128) -> u64 {
    let p = spec_lang_ir::load_sources(vec![("m".into(), "m.slg".into(), source.to_string())]);
    let p = p.unwrap_or_else(|f| panic!("{}", f.render()));
    let lir = spec_lang_lir::lower(&Checked::typed(p).unwrap()).unwrap_or_else(|ds| panic!("{ds:?}"));
    let rule = lir.rules.iter().position(|r| r.info.qualified == rule).unwrap();
    with_stack(|| {
        let mut m = Machine::new(&lir).unwrap_or_else(|_| panic!("no machine"));
        let before = m.steps_left();
        let ended = m.call_rule(spec_lang_ir::RuleId(rule as u32), vec![Some(Value::Int(n - 1))]);
        assert!(ended.is_ok(), "{n}: {ended:?}");
        before - m.steps_left()
    })
}

#[test]
fn twice_as_many_runs_take_twice_the_steps() {
    let [some, more] = [500, 1_000].map(|n| steps(CHAIN, "m.down", n));
    assert!(more < some * 21 / 10, "{some} steps for 500 runs, {more} for 1,000");
}

#[test]
fn twice_as_many_deliveries_take_twice_the_steps() {
    let [some, more] = [500, 1_000].map(|n| steps(CROWD, "m.ring", n));
    assert!(more < some * 22 / 10, "{some} steps for 1,000 deliveries, {more} for 2,000");
}
