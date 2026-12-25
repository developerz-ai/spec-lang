//! A changed encoder has another version. A `proven` row names the version whose terms its certificate is about, so one
//! number must not mean two translations.
//!
//! `encoding.lock` has a digest for each version: of every fact and every claim that it makes of `encoding.slg`, a
//! program that uses each form once. A form that is not in there changes without a word, so whoever teaches the encoder
//! a new one adds it to the program.
#![allow(clippy::panic, clippy::unwrap_used)]

use spec_lang_ir::{FnId, LawId, RuleId};
use spec_lang_lir::Lir;
use spec_lang_lir::facts::Facts;
use spec_lang_prove::encode::law::Place;
use spec_lang_prove::encode::{Encoder, Entry, VERSION};
use spec_lang_types::Checked;
use spec_lang_world::stack::with_stack;
use std::fmt::Write;
use std::path::Path;

/// Version 1 had no digest.
const FIRST: u32 = 2;

fn read(name: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(name)).unwrap()
}

fn lowered() -> Lir {
    let loaded = spec_lang_ir::load_sources(vec![("m".into(), "m.slg".into(), read("encoding.slg"))]);
    let checked =
        Checked::typed(loaded.unwrap_or_else(|f| panic!("{}", f.render()))).unwrap_or_else(|f| panic!("{f:?}"));
    spec_lang_lir::lower(&checked).unwrap()
}

/// What the encoder says of one declaration: its terms, each a line that names those in it by their lines, then each
/// fact and claim, and what it did not look into.
fn text(name: &str, enc: &Encoder<'_>) -> String {
    let mut out = format!("== {name}\n");
    let bank = &enc.terms.bank;
    for n in 0..u32::try_from(bank.size()).unwrap() {
        let term = bank.term(spec_lang_proof::TermId(n)).unwrap();
        let args: Vec<u32> = term.args.iter().map(|a| a.0).collect();
        writeln!(out, "{n}: {:?} {args:?}", term.op).unwrap();
    }
    for entry in &enc.log {
        match entry {
            Entry::Fact { term, since, .. } => writeln!(out, "{since:?} {}", term.0).unwrap(),
            Entry::Claim(c) => writeln!(out, "{} {} {}", c.key, c.path.0, c.goal.0).unwrap(),
        }
    }
    enc.not_seen.iter().for_each(|n| writeln!(out, "not seen: {}", n.what).unwrap());
    out
}

/// Every declaration of the program, and every law at the places it is asked.
fn encoded(lir: &Lir) -> String {
    let facts = Facts::of(lir);
    let mut out = String::new();
    for (n, d) in (0..).zip(&lir.fns) {
        let mut enc = Encoder::new(lir, &facts, &d.info.qualified).unwrap();
        let ended = enc.function(FnId(n)).map(|_| "").map_err(|gone| format!("{gone:?}"));
        out += &format!("{}{ended:?}\n", text(&d.info.qualified, &enc));
    }
    for (n, d) in (0..).zip(&lir.rules) {
        let mut enc = Encoder::new(lir, &facts, &d.info.qualified).unwrap();
        let ended = enc.rule(RuleId(n)).map(|_| "").map_err(|gone| format!("{gone:?}"));
        out += &format!("{}{ended:?}\n", text(&d.info.qualified, &enc));
    }
    for (n, law) in (0..).zip(&lir.laws) {
        let mut enc = Encoder::new(lir, &facts, &law.info.qualified).unwrap();
        let mut places =
            vec![if law.trace.is_none() { Place::Nowhere } else { Place::World(enc.any_world().unwrap()) }];
        for r in &law.traced {
            places.push(Place::Step(Box::new(enc.step(*r).unwrap())));
        }
        for at in &places {
            let said = enc.said(LawId(n), at, false).map(|s| [s.typed.0, s.answers.0, s.holds.0]);
            out += &format!("{said:?}\n");
        }
        out += &text(&law.info.qualified, &enc);
    }
    out
}

/// FNV-1a.
fn hash(text: &str) -> String {
    let one = |hash: u64, byte: u8| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    format!("{:016x}", text.bytes().fold(0xcbf2_9ce4_8422_2325, one))
}

#[test]
fn a_changed_encoding_has_a_new_version() {
    let lock = read("encoding.lock");
    let lines = lock.lines().filter(|line| !line.starts_with('#')).map(|line| line.split_once(' ').unwrap());
    let versions: Vec<(u32, &str)> = lines.map(|(version, hash)| (version.parse().unwrap(), hash)).collect();
    let numbers: Vec<u32> = versions.iter().map(|&(version, _)| version).collect();
    assert_eq!(numbers, (FIRST..=VERSION).collect::<Vec<_>>(), "encoding.lock has one line per version, up to VERSION");
    let now = with_stack(|| hash(&encoded(&lowered())));
    assert_eq!(
        versions.last().map(|&(_, hash)| hash),
        Some(now.as_str()),
        "what the encoder makes of encoding.slg is not what version {VERSION} made of it: raise VERSION in \
         src/encode/mod.rs, and add the line for it to tests/encoding.lock"
    );
}
