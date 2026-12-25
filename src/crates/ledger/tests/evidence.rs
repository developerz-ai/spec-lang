//! The ledger: what it says, how it merges, and what it refuses.

#![allow(clippy::unwrap_used)]

use spec_lang_ledger::{Ledger, Level, Row, With};
use std::collections::{BTreeMap, BTreeSet};

fn row(kind: &str, level: Level, trusts: &[&str]) -> Row {
    let trusts = trusts.iter().map(|t| t.to_string()).collect();
    Row { kind: kind.into(), level, hash: "p:9f".into(), trusts, beside: BTreeMap::new() }
}

fn ledger(rows: Vec<(&str, Row)>) -> Ledger {
    let with = With { kernel: 2, encode: 1, steps: 4000, runs: 100, seed: u64::MAX };
    Ledger { with, rows: rows.into_iter().map(|(claim, row)| (claim.to_string(), row)).collect() }
}

fn four() -> Ledger {
    let writes = |all: &[&str]| all.iter().map(|s| s.to_string()).collect::<BTreeSet<_>>();
    let beside = BTreeMap::from([("m.tick".into(), writes(&["n"])), ("m.fall".into(), writes(&["n", "k"]))]);
    ledger(vec![
        ("m.b#at", row("type", Level::Sampled { runs: 55 }, &[])),
        ("m.a#claims", row("claims", Level::Proven { count: 3 }, &["kernel@2:assumed", "encode@1:sampled"])),
        ("m.b#to", row("need", Level::Stated, &[])),
        ("m.turns", Row { beside, ..row("law", Level::Bounded { steps: 4, values: 12 }, &[]) }),
    ])
}

const TEXT: &str = r#"{"ledger":3,"by":"0.1.0","kernel":2,"encode":1,"steps":4000,"runs":100,"seed":18446744073709551615}
{"claim":"m.a#claims","kind":"claims","static":"proven","count":3,"hash":"p:9f","trusts":["encode@1:sampled","kernel@2:assumed"]}
{"claim":"m.b#at","kind":"type","static":"sampled","runs":55,"hash":"p:9f","trusts":[]}
{"claim":"m.b#to","kind":"need","static":"stated","hash":"p:9f","trusts":[]}
{"claim":"m.turns","kind":"law","static":"bounded","steps":4,"values":12,"hash":"p:9f","trusts":[],"beside":{"m.fall":["k","n"],"m.tick":["n"]}}
"#;

#[test]
fn a_claim_has_a_line_of_its_own_in_the_order_of_the_names() {
    assert_eq!(four().to_string(), TEXT.replace("0.1.0", env!("CARGO_PKG_VERSION")));
}

#[test]
fn what_is_written_is_read_back() {
    for l in [four(), ledger(vec![])] {
        assert_eq!(Ledger::read(&l.to_string()), Ok(l));
    }
}

#[test]
fn what_is_no_ledger_is_refused_with_its_line() {
    let refused = |text: &str, why: &str| {
        let e = Ledger::read(text).unwrap_err();
        assert!(e.contains(why), "{e}");
    };
    refused("", "empty");
    refused("{}\n", "line 1: no number `ledger`");
    refused(&TEXT.replace("\"static\":\"stated\"", "\"static\":\"certain\""), "line 4: `certain` is no level");
    refused(&TEXT.replace("\"count\":3,", ""), "line 2: no number `count`");
    refused(&TEXT.replace("\"values\":12,", ""), "line 5: no number `values`");
    refused(&TEXT.replace("m.b#to", "m.b#at"), "line 4: `m.b#at` stands here twice");
    refused(&TEXT.replace("\"runs\":55", "\"runs\":-1"), "line 3: `runs` is out of range");
    refused(&TEXT.replace("\"m.tick\":[\"n\"]", "\"m.tick\":\"n\""), "line 5: no list `beside`");
    refused(&TEXT.replace("[\"k\",\"n\"]", "[\"k\",7]"), "line 5: `beside` holds what is no text");
    refused(&format!("{TEXT}<<<<<<< ours\n"), "line 6");
}

/// What nobody knows was not written by `prove`, and would stand there as if somebody had looked.
#[test]
fn a_key_that_nobody_knows_is_refused_with_its_line() {
    let refused = |from: &str, to: &str, why: &str| {
        assert!(TEXT.contains(from), "{from}");
        assert_eq!(Ledger::read(&TEXT.replacen(from, to, 1)), Err(why.to_string()));
    };
    refused("\"seed\":", "\"checked\":true,\"seed\":", "line 1: nobody knows `checked`");
    refused("\"count\":3", "\"count\":3,\"by\":\"hand\"", "line 2: nobody knows `by`");
    refused("\"runs\":55", "\"runs\":55,\"runz\":60", "line 3: nobody knows `runz`");
    // Known, and nothing that this level has.
    refused("\"static\":\"stated\"", "\"static\":\"stated\",\"count\":3", "line 4: nobody knows `count`");
}

#[test]
fn only_a_later_format_is_later() {
    let of = |n: i32| format!("{{\"ledger\":{n},\"more\":true}}\n");
    assert!(Ledger::is_later(&of(4)));
    assert!(![of(3), of(1), TEXT.into(), String::new(), "<<<<<<< ours\n".into()].iter().any(|t| Ledger::is_later(t)));
}

/// Whoever cannot read a file learns who wrote it and what to do.
#[test]
fn a_file_of_another_format_says_who_wrote_it() {
    let refused = |header: &str| Ledger::read(&format!("{header}\n")).unwrap_err();
    let own = env!("CARGO_PKG_VERSION");
    assert_eq!(
        refused(r#"{"ledger":1,"kernel":2,"encode":1,"steps":4000,"runs":100,"seed":0}"#),
        format!(
            "line 1: this is ledger 1, written by an earlier spec-lang, and spec-lang {own} reads ledger 3: \
             `spec-lang prove` writes it anew"
        )
    );
    assert_eq!(
        refused(r#"{"ledger":4,"by":"4.5.6","more":true}"#),
        format!(
            "line 1: this is ledger 4, written by spec-lang 4.5.6, and spec-lang {own} reads ledger 3: that version \
             reads it"
        )
    );
}

/// A release alone makes no committed file stale.
#[test]
fn who_wrote_it_is_no_part_of_what_it_says() {
    assert_eq!(Ledger::read(&TEXT.replace("0.1.0", "0.0.1")), Ok(four()));
}
