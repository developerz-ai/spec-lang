//! The evaluator of the LIR against the rows that hold the engine: `engine/vectors/*.tsv`, which other programs
//! worked out from the design.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "../../engine/vectors/rows.rs"]
mod rows;

use spec_lang_lir::eval::show::show;
use spec_lang_lir::eval::{Env, Halt, Machine};
use spec_lang_lir::lower;
use spec_lang_types::Checked;

/// What the evaluator makes of the constants.
fn values(program: &Checked, consts: &[usize]) -> Vec<String> {
    let lir = lower(program).unwrap_or_else(|errors| panic!("{errors:?}"));
    let mut m = Machine::new(&lir).unwrap();
    let one = |i: &usize| match m.eval(&mut Env::default(), &lir.consts[*i].value) {
        Ok(v) => show(&lir, &v),
        Err(Halt::Fatal(d) | Halt::Check(d)) => d.code.to_string(),
        Err(Halt::Fail(f)) => f.name.clone(),
        Err(other) => panic!("{other:?}"),
    };
    consts.iter().map(one).collect()
}

#[test]
fn a_time_is_what_another_program_says() {
    rows::agree(include_str!("../../engine/vectors/time.tsv"), 1099, values);
}

#[test]
fn a_decimal_is_what_another_program_says() {
    rows::agree(include_str!("../../engine/vectors/money.tsv"), 1864, values);
}

#[test]
fn a_float_is_what_another_program_says() {
    rows::agree(include_str!("../../engine/vectors/floats.tsv"), 3400, values);
}

#[test]
fn a_quantity_is_what_another_program_says() {
    rows::agree(include_str!("../../engine/vectors/units.tsv"), 446, values);
}

#[test]
fn bytes_are_what_another_program_says() {
    rows::agree(include_str!("../../engine/vectors/bytes.tsv"), 1174, values);
}

#[test]
fn a_word_is_what_another_program_says() {
    rows::agree(include_str!("../../engine/vectors/words.tsv"), 11352, values);
}
