//! Numbers: literals, arithmetic, order, members and text against `vectors/*.tsv`, which other programs worked out from
//! the design, and the two words of core that say when something falls due.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_engine::display::show;
use spec_lang_engine::{Halt, Interp};
use spec_lang_ir::{Expect, load_sources};
use spec_lang_types::Checked;
use std::collections::BTreeMap;

/// A row of a vector file: an expression, the type its place has when it has one, its value.
struct Row<'v> {
    e: &'v str,
    place: &'v str,
    want: &'v str,
}

/// For each row the text of its value, or what it is refused with: by the front end, by its type or by the engine. All
/// stand in one program, each on a line of its own, after the lines `consts`; one that is refused is left out of the
/// next attempt.
fn values(consts: &[&str], rows: &[Row]) -> Vec<String> {
    let mut refused: BTreeMap<usize, String> = BTreeMap::new();
    let program = loop {
        let line = |(i, r): (usize, &Row)| match (refused.contains_key(&i), r.place) {
            (true, _) => String::new(),
            (false, "") => format!("const x{i} = {};", r.e),
            (false, place) => format!("const x{i}: {place} = {};", r.e),
        };
        let lines: Vec<String> =
            consts.iter().map(|c| (*c).to_string()).chain(rows.iter().enumerate().map(line)).collect();
        let src = lines.join("\n");
        let errors = match load_sources(vec![("m".into(), "m.slg".into(), src.clone())]) {
            Ok(p) => match Checked::typed(p) {
                Ok(p) => break p,
                Err(errors) => errors,
            },
            Err(f) => f.errors,
        };
        for d in errors {
            let at = src[..d.span.unwrap().lo as usize].matches('\n').count();
            let row = at.checked_sub(consts.len()).unwrap_or_else(|| panic!("{}: {}", consts[at], d.message));
            refused.entry(row).or_insert(d.code.to_string());
        }
    };
    let mut it = Interp::new(&program).unwrap();
    let mut one = |i: usize| {
        let name = format!("x{i}");
        let c = program.prog.consts.iter().find(|c| c.info.name == name).unwrap();
        match it.eval_closed(&c.value) {
            Ok(v) => show(&program.prog, &v),
            Err(Halt::Fatal(d) | Halt::Check(d)) => d.code.to_string(),
            Err(Halt::Fail(f)) => f.name.clone(),
            Err(other) => panic!("{}: {other:?}", rows[i].e),
        }
    };
    (0..rows.len()).map(|i| refused.get(&i).cloned().unwrap_or_else(|| one(i))).collect()
}

/// Holds the engine to `count` rows. A line `const ..` is declared beside them.
fn agree(vectors: &'static str, count: usize) {
    let (consts, rows): (Vec<&str>, Vec<&str>) = vectors.lines().partition(|l| l.starts_with("const "));
    let row = |l: &&'static str| {
        let [e, place, want] = l.split('\t').collect::<Vec<_>>().try_into().unwrap();
        Row { e, place, want }
    };
    let rows: Vec<Row> = rows.iter().map(row).collect();
    assert_eq!(rows.len(), count);
    let got = values(&consts, &rows);
    let wrong: Vec<String> = std::iter::zip(&rows, &got)
        .filter(|(r, got)| r.want != **got)
        .map(|(r, got)| format!("{} {}: {got}, not {}", r.e, r.place, r.want))
        .collect();
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn a_time_is_what_another_program_says() {
    agree(include_str!("vectors/time.tsv"), 1099);
}

#[test]
fn a_decimal_is_what_another_program_says() {
    agree(include_str!("vectors/money.tsv"), 1861);
}

#[test]
fn a_float_is_what_another_program_says() {
    agree(include_str!("vectors/floats.tsv"), 3380);
}

#[test]
fn a_quantity_is_what_another_program_says() {
    agree(include_str!("vectors/units.tsv"), 445);
}

#[test]
fn a_word_is_what_another_program_says() {
    agree(include_str!("vectors/words.tsv"), 11345);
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
