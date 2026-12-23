//! The automaton against another engine: `vectors/patterns.tsv` holds random patterns of the dialect, texts, and what
//! Python's `re` says of each (`vectors/patterns.py`).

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
    let (mut yes, mut no) = (0, 0);
    let mut last: Option<(String, Automaton)> = None;
    for line in VECTORS.lines() {
        let [pattern, given, want] =
            line.split('\t').map(text).collect::<Vec<_>>().try_into().unwrap_or_else(|f| panic!("{f:?}"));
        if last.as_ref().is_none_or(|(p, _)| *p != pattern) {
            let automaton =
                Automaton::compile(&pattern).unwrap_or_else(|e| panic!("{pattern}: {} at {}", e.what, e.at));
            last = Some((pattern.clone(), automaton));
        }
        let took = last.as_ref().is_some_and(|(_, a)| a.matches(&given));
        assert_eq!(took, want == "yes", "{pattern:?} on {given:?}");
        if took { yes += 1 } else { no += 1 }
    }
    assert!(yes > 1000 && no > 1000, "{yes} texts taken, {no} not");
}
