//! What a check draws: the printed programs `src/corpus/draws-of-*` give the digests that programs give which share no
//! code with any side.

#![allow(clippy::panic, clippy::expect_used)]

mod support;

use spec_lang_lir::{Lir, eval};
use spec_lang_types::Checked;
use spec_lang_wire::Json;
use spec_lang_world::Config;
use support::{bun, lines, project};

/// The text of a program of `corpus/`, and its digests.
macro_rules! draws {
    ($program:literal) => {
        agree(
            $program,
            include_str!(concat!("../../../corpus/", $program, "/draws.slg")),
            include_str!(concat!("../../../corpus/", $program, "/digests.tsv")),
        )
    };
}

fn lowered(source: &str) -> Lir {
    let program = spec_lang_ir::load_sources(vec![("draws".into(), "draws.slg".into(), source.into())]);
    let program = program.unwrap_or_else(|f| panic!("{}", f.render()));
    spec_lang_lir::lower(&Checked::typed(program).expect("it has types")).expect("it lowers")
}

fn agree(name: &str, source: &str, digests: &str) {
    let said = lines(&bun(&project(name, &lowered(source)), &["test/run.ts"]));
    let digest = |line: &String| {
        let check = Json::parse(line).expect("JSON");
        let field = |f: &str| check.get(f).and_then(Json::as_str).unwrap_or("none").to_string();
        format!("{}\t{}\n", field("check"), field("digest"))
    };
    assert_eq!(said.iter().map(digest).collect::<String>(), digests, "{said:?}");
}

#[test]
fn a_seed_draws_what_another_program_says() {
    draws!("draws-of-a-seed");
}

#[test]
fn so_do_lengths_of_time() {
    draws!("draws-of-time");
}

#[test]
fn so_does_every_other_number() {
    draws!("draws-of-numbers");
}

#[test]
fn so_do_texts_of_a_pattern() {
    draws!("draws-of-patterns");
}

/// An amount near one that is mentioned may be past an Int in units of the last digit: then it is near nothing.
#[test]
fn what_no_int_holds_is_not_drawn() {
    let source = "test near(n: Int, a: Decimal[2]) = {
        assert n == 10_000_000_000_000_000_000_000_000_000_000_000_000 or a == a;
    }";
    let lir = lowered(source);
    let digest = eval::run_all(&lir, Config { digests: true, ..Config::default() })[0].digest.expect("it passes");
    agree("no-int", source, &format!("draws.near\t{digest}\n"));
}
