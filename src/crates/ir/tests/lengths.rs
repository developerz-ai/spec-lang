//! The lengths of time that a program names: what time passes by in a trace is drawn near one of them.

#![allow(clippy::panic)]

use spec_lang_ir::load_sources;

const S: i128 = 1_000_000_000;

fn lengths(src: &str) -> Vec<i128> {
    let p = load_sources(vec![("m".into(), "m.slg".into(), src.into())]).unwrap_or_else(|f| panic!("{}", f.render()));
    p.lengths().into_iter().collect()
}

#[test]
fn a_length_counts_wherever_the_program_says_it() {
    assert_eq!(lengths("state n: Int = 0; rule up() = { n = n + 1; }"), []);
    assert_eq!(lengths("state n: Int = 0; rule up() = { if now() > 7s { n = n + 1; } }"), [7 * S]);
    assert_eq!(lengths("state n: Int = 0; @on(every(3s)) rule up() = { n = n + 1; }"), [3 * S]);
    let task = "state n: Int = 0; rule up() = { n = n + 1; }";
    assert_eq!(lengths(&format!("{task} @within(5s, over: refuse) task work() = {{ up(); }}")), [5 * S]);
    assert_eq!(lengths(&format!("{task} @retry(3, backoff: 9s) task work() = {{ up(); }}")), [9 * S]);
    assert_eq!(lengths(&format!("{task} @retry(3, backoff: exponential) task work() = {{ up(); }}")), []);
}
