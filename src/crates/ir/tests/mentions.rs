//! What a check is written with, itself and all it reaches: what its draws lean on.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_ir::{Mentions, load_sources, mentions};

/// The numbers, the texts and the names of the constants that the declaration `m.<name>` of `src` mentions.
fn of(src: &str, name: &str) -> (Vec<i128>, Vec<String>, Vec<String>) {
    let p = load_sources(vec![("m".into(), "m.slg".into(), src.into())]).unwrap_or_else(|f| panic!("{}", f.render()));
    let Mentions { ints, texts, consts, .. } = mentions(&p, p.find_decl(&format!("m.{name}")).unwrap());
    (ints, texts, consts.iter().map(|c| p.constant(*c).info.name.clone()).collect())
}

fn ints(src: &str) -> Vec<i128> {
    of(src, "t").0
}

#[test]
fn a_number_counts_wherever_it_is_written() {
    assert_eq!(ints("test t(n: Int) = { assert n < 12; }"), [12]);
    // A sign belongs to its number, which counts without it too.
    assert_eq!(ints("test t(n: Int) = { assert n != -7; }"), [-7, 7]);
    // The ends of a range as they are written: as a type, as a value.
    assert_eq!(ints("test t(n: 3..<9) = { assert n > 0; }"), [0, 3, 9]);
    assert_eq!(ints("test t(n: Int) = { for i in 20..=30 { assert i != n or i == n; } }"), [20, 30]);
    // In a pattern of either kind of `match`, and in one inside a function.
    assert_eq!(ints("test t(n: Int) = { let k = match n { 40 => 1; _ => 2; } assert k > 0; }"), [0, 1, 2, 40]);
    assert_eq!(ints("test t(n: Int) = { match n { 60 => { assert n > 1; } _ => { assert n != 65; } } }"), [1, 60, 65]);
    let inside =
        "test t(n: Int) = { assert [1].all(x => { match n { 80 => { assert x == 1; } _ => { } } return true; }); }";
    assert_eq!(ints(inside), [1, 80]);
}

/// In nanoseconds, and apart from the whole numbers.
#[test]
fn a_length_of_time_counts_as_one() {
    const SRC: &str = "
        type Wait = 5ms..=1h;
        test t(w: Wait) = { assert w != 90s and -2us < w and 7 * 1ns < w; }
    ";
    let p = load_sources(vec![("m".into(), "m.slg".into(), SRC.into())]).unwrap_or_else(|f| panic!("{}", f.render()));
    let found = mentions(&p, p.find_decl("m.t").unwrap());
    assert_eq!(found.times, [-2_000, 1, 2_000, 5_000_000, 90_000_000_000, 3_600_000_000_000]);
    assert_eq!(found.ints, [7]);
}

#[test]
fn what_a_check_reaches_counts_as_its_own() {
    const SRC: &str = "
        type Seat = Int where self > floor() and self != blocked;
        type Row(at: Seat, label: Text = \"none yet\");
        const blocked: Int = 77;
        const loose = 88;
        fn floor() -> Int = 11;
        fn other() -> Int = 22;
        state rows: Map[Int, Row];
        state free: 0..=33 = 0;
        @guard(n < loose else TooMany)
        rule put(n: Int) = { rows[n] = Row(12); }
        law held(calls: Trace[put]) = calls.states.all(w => w.rows.size >= 0);
        test t(r: Row) = { assert r == r; }
    ";
    assert_eq!(of(SRC, "t"), (vec![11, 77], vec!["none yet".into()], vec!["blocked".into()]));
    // The law names a state only as `w.rows`; the constant without a written type says no type to draw it at.
    assert_eq!(of(SRC, "held"), (vec![0, 11, 12, 77, 88], vec!["none yet".into()], vec!["blocked".into()]));
}

/// A trace starts after calls of any rule beside the ones it calls, and a rule is reached only with what its guard asks.
#[test]
fn a_law_mentions_what_may_come_before_its_trace() {
    const SRC: &str = "
        state open: Bool = false;
        @guard(word == \"sesame\" else NotTheWord)
        rule say(word: Text) = { open = true; }
        rule look() -> Bool = { return open; }
        law shut(t: Trace[look]) = t.states.all(w => not w.open);
    ";
    assert_eq!(of(SRC, "shut").1, ["sesame"]);
}

#[test]
fn the_rows_of_a_declaration_are_examples_of_it() {
    const SRC: &str = "
        fn only_in_a_row() -> Int = 5;
        @cases(1000 -> 2000, only_in_a_row() -> 10, 0 -> fail Zero)
        fn twice(n: Int) -> Int = { if n == 0 { fail Zero; } return n * 2; }
        test t(n: 1..=9) = { assert twice(n) > n; }
    ";
    assert_eq!(ints(SRC), [0, 1, 2, 9]);
}

#[test]
fn a_text_counts_when_it_is_no_sentence() {
    let texts = |src: &str| of(src, "t").1;
    assert_eq!(
        texts("test t(x: Text) = { assert x != \"b\" and x != \"a\" or \"{x}, too\" != \"\"; }"),
        [", too", "a", "b"]
    );
    let (longest, longer) = ("é".repeat(24), "é".repeat(25));
    assert_eq!(texts(&format!("test t(x: Text) = {{ assert x != \"{longest}\" or x != \"{longer}\"; }}")), [longest]);
}
