//! Numbers: literals, arithmetic, order, members and text against `vectors/*.tsv`, which other programs worked out from
//! the design, and the two words of core that say when something falls due.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "../vectors/rows.rs"]
mod rows;

use spec_lang_engine::display::show;
use spec_lang_engine::{Halt, Interp};
use spec_lang_ir::{Expect, load_sources};
use spec_lang_types::Checked;

/// What the engine makes of the constants.
fn values(program: &Checked, consts: &[usize]) -> Vec<String> {
    let mut it = Interp::new(program).unwrap();
    let one = |i: &usize| match it.eval_closed(&program.prog.consts[*i].value) {
        Ok(v) => show(&program.prog, &v),
        Err(Halt::Fatal(d) | Halt::Check(d)) => d.code.to_string(),
        Err(Halt::Fail(f)) => f.name.clone(),
        Err(other) => panic!("{other:?}"),
    };
    consts.iter().map(one).collect()
}

fn agree(vectors: &str, count: usize) {
    rows::agree(vectors, count, values);
}

#[test]
fn a_time_is_what_another_program_says() {
    agree(include_str!("../vectors/time.tsv"), 1099);
}

#[test]
fn a_decimal_is_what_another_program_says() {
    agree(include_str!("../vectors/money.tsv"), 1864);
}

#[test]
fn a_float_is_what_another_program_says() {
    agree(include_str!("../vectors/floats.tsv"), 3400);
}

#[test]
fn a_quantity_is_what_another_program_says() {
    agree(include_str!("../vectors/units.tsv"), 446);
}

#[test]
fn a_word_is_what_another_program_says() {
    agree(include_str!("../vectors/words.tsv"), 11352);
}

#[test]
fn bytes_are_what_another_program_says() {
    agree(include_str!("../vectors/bytes.tsv"), 1174);
}

/// The rows of `next_every` and `next_tick` in `libs/core/vocab.slg`.
#[test]
fn the_times_of_core_fall_due_as_their_rows_say() {
    let loaded = load_sources(vec![("m".into(), "m.slg".into(), "const one = 1;".into())]).unwrap();
    let program = Checked::typed(loaded).unwrap();
    let mut it = Interp::new(&program).unwrap();
    let mut rows = 0;
    for name in ["next_every", "next_tick"] {
        let f = program.prog.fns.iter().position(|f| f.info.name == name).unwrap();
        for case in &program.prog.fns[f].cases {
            let args = case.args.iter().map(|a| a.as_ref().map(|a| it.eval_closed(a).unwrap())).collect();
            let Expect::Value(want) = &case.expect else { panic!("{name} fails") };
            let want = it.eval_closed(want).unwrap();
            let got = it.call_fn(spec_lang_ir::FnId(u32::try_from(f).unwrap()), &[], args).unwrap();
            assert_eq!(show(&program.prog, &got), show(&program.prog, &want), "{name}, row {rows}");
            rows += 1;
        }
    }
    assert_eq!(rows, 7);
}
