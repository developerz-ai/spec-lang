//! The automaton against another engine: `vectors/patterns.tsv` holds random patterns of the dialect, texts, and what
//! `re.fullmatch` of Python says of each (`vectors/patterns.py`).

#![allow(clippy::panic)]

use spec_lang_world::Automaton;

const VECTORS: &str = include_str!("../vectors/patterns.tsv");

/// The text a field of the table stands for: `\u{A}` is a character by its number.
fn text(field: &str) -> String {
    let mut parts = field.split("\\u{");
    let mut out = parts.next().unwrap_or("").to_string();
    for part in parts {
        let Some((code, rest)) = part.split_once('}') else { panic!("{field}") };
        out.extend(u32::from_str_radix(code, 16).ok().and_then(char::from_u32));
        out.push_str(rest);
    }
    out
}

#[test]
fn the_automaton_says_what_another_engine_says() {
    let (mut patterns, mut yes, mut no) = (0, 0, 0);
    for line in VECTORS.lines() {
        let mut fields = line.split('\t').map(text);
        let pattern = fields.next().unwrap_or_default();
        let automaton = Automaton::compile(&pattern).unwrap_or_else(|e| panic!("{pattern}: {} at {:?}", e.what, e.at));
        patterns += 1;
        for field in fields {
            let (sign, given) = field.split_at(1);
            assert_eq!(automaton.matches(given), sign == "+", "{pattern:?} on {given:?}");
            if sign == "+" { yes += 1 } else { no += 1 }
        }
    }
    assert!(patterns == 3000 && yes > 8000 && no > 8000, "{patterns} patterns, {yes} texts taken, {no} not");
}
