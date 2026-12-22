//! `Time`: literals, arithmetic, order, members and text against `vectors/time.tsv`, which another program worked out,
//! and the two words of core that say when something falls due.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_engine::display::show;
use spec_lang_engine::{Halt, Interp};
use spec_lang_ir::{Expect, load_sources};
use spec_lang_types::Checked;

const VECTORS: &str = include_str!("vectors/time.tsv");

/// The text of the value of `e`, or the code it is refused with: by the front end, by its type or by the engine.
fn value(e: &str) -> String {
    let src = format!("const x = {e};");
    let program = match load_sources(vec![("m".into(), "m.slg".into(), src)]) {
        Ok(p) => p,
        Err(f) => return f.errors[0].code.to_string(),
    };
    let program = match Checked::typed(program) {
        Ok(p) => p,
        Err(errors) => return errors[0].code.to_string(),
    };
    match Interp::new(&program).and_then(|mut it| it.eval_closed(&program.prog.consts[0].value)) {
        Ok(v) => show(&program.prog, &v),
        Err(Halt::Fatal(d) | Halt::Check(d)) => d.code.to_string(),
        Err(Halt::Fail(f)) => f.name.clone(),
        Err(other) => panic!("{e}: {other:?}"),
    }
}

#[test]
fn a_time_is_what_another_program_says() {
    let lines: Vec<(&str, &str)> = VECTORS.lines().map(|l| l.split_once('\t').unwrap()).collect();
    assert_eq!(lines.len(), 1099);
    let wrong: Vec<String> = lines
        .iter()
        .map(|(e, want)| (e, want, value(e)))
        .filter(|(_, want, got)| got != *want)
        .map(|(e, want, got)| format!("{e}: {got}, not {want}"))
        .collect();
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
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
