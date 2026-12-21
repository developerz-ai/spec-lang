//! Identity: kept by a move that is recorded, and found again after one that is not.

#![allow(clippy::unwrap_used, clippy::panic)]

mod support;

use spec_lang_ident::{Index, Moves};
use support::*;

/// The moves between two programs, each a list of modules.
fn found(before: &[(&str, &str)], after: &[(&str, &str)]) -> Vec<(String, String)> {
    let none = Moves::default();
    Moves::found(&Index::of(&program(before), &none), &Index::of(&program(after), &none))
}

fn pairs(of: &[(&str, &str)]) -> Vec<(String, String)> {
    of.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
}

const BOARD: &str = "type No = 1..=9;\nstate n: No = 1;\nrule up() = { n = twice(n); }\n\
                     fn twice(k: No) -> No = if k > 4 then k else half(k * 2) * 2;\n\
                     fn half(k: No) -> No = if k < 2 then k else twice(k - 1);";

#[test]
fn a_renamed_file_moves_all_it_holds() {
    let moved = found(&[("a.board", BOARD)], &[("b.list", BOARD)]);
    // `twice` and `half` name each other: neither is found without the other.
    let want = ["No", "n", "up", "twice", "half"].map(|d| (format!("a.board.{d}"), format!("b.list.{d}")));
    assert_eq!(moved, want);
}

#[test]
fn a_renamed_declaration_is_found_by_what_it_says() {
    let new = BOARD.replace("rule up", "rule raise");
    assert_eq!(found(&[("m", BOARD)], &[("m", &new)]), pairs(&[("m.up", "m.raise")]));
    // Changed as well: a deletion and an addition.
    assert_eq!(found(&[("m", BOARD)], &[("m", &new.replace("twice(n)", "half(n)"))]), []);
}

#[test]
fn two_candidates_are_no_move() {
    let twins = "fn a() -> Int = 1;\nfn b() -> Int = 1;";
    assert_eq!(found(&[("m", twins)], &[("k", twins)]), []);
    assert_eq!(found(&[("m", "fn a() -> Int = 1;")], &[("m", "fn b() -> Int = 1;\nfn c() -> Int = 1;")]), []);
    // What leans on an ambiguous one is not found either: which one does it name?
    let user = format!("{twins}\nfn c() -> Int = a();");
    assert_eq!(found(&[("m", &user)], &[("k", &user)]), []);
    // Twins that name different things are told apart by them.
    let told = "const x: Int = 1;\nconst y: Text = \"\";\nfn a() -> Bool = same(x);\nfn b() -> Bool = same(y);\n";
    let same = "fn same(k: Int) -> Bool = true;";
    let moved = found(&[("m", &format!("{told}{same}"))], &[("k", &format!("{told}{same}"))]);
    assert_eq!(moved.len(), 5, "{moved:?}");
}

#[test]
fn a_move_that_was_found_keeps_every_hash() {
    let (before, after) = (program(&[("a.board", BOARD)]), program(&[("b.list", BOARD)]));
    let none = Moves::default();
    let old = Index::of(&before, &none);
    let mut moves = Moves::default();
    for (from, to) in Moves::found(&old, &Index::of(&after, &none)) {
        moves.moved(&from, &to);
    }
    let new = Index::of(&after, &moves);
    for (a, b) in old.decls.iter().zip(&new.decls) {
        assert_eq!((&a.id, a.body, a.iface), (&b.id, b.body, b.iface), "{} {}", a.name, b.name);
        assert_ne!((&a.name, a.text), (&b.name, b.text));
    }
}

#[test]
fn an_identity_is_given_once() {
    let mut moves = Moves::default();
    moves.moved("m.a", "m.b");
    moves.moved("m.b", "k.c");
    assert_eq!(moves.id_of("k.c"), "m.a");
    assert_eq!(moves.id_of("m.b"), "m.b");
    // A new `m.a` is not the old one, nor is the one after that.
    assert_eq!(moves.id_of("m.a"), "m.a~2");
    moves.moved("m.a", "m.d");
    assert_eq!((moves.id_of("m.d"), moves.id_of("m.a")), ("m.a~2".into(), "m.a~3".into()));
    // Back under its first name, a declaration needs no entry.
    moves.moved("k.c", "m.a");
    assert_eq!(moves.iter().collect::<Vec<_>>(), [("m.d", "m.a~2")]);
}
