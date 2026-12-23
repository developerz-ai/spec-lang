//! The program's text patterns: what `Lir::patterns` compiled them to, as tables. A `Regex` is one of them.

use crate::decls::{Unit, banner};
use crate::names::{comment, string_literal};
use spec_lang_lir::{Automaton, ClaimId, Lir};
use std::fmt::Write;

/// The header every file with a `Regex` includes.
pub const HEADER: &str = "program/patterns.hpp";

/// The C++ name of a pattern, by its index.
pub fn name(index: i128) -> String {
    format!("program::pattern_{index}")
}

/// `program/patterns`, where the program has any.
pub fn patterns(lir: &Lir) -> Vec<Unit> {
    if lir.patterns.is_empty() {
        return Vec::new();
    }
    let what = "the program's text patterns";
    let mut h = banner(what);
    h.push_str("#pragma once\n\n#include \"rt/pattern.hpp\"\n\nnamespace program {\n\n");
    let mut c = banner(what);
    let _ = writeln!(
        c,
        "#include \"{HEADER}\"\n\nnamespace program {{\n\nnamespace {{\nusing namespace std::string_view_literals;  // NOLINT: literal suffixes only\n"
    );
    let mut defined = String::new();
    for (i, p) in lir.patterns.iter().enumerate() {
        let said = comment(&format!("re\"{}\"", p.text));
        let _ = writeln!(h, "{said}extern const rt::Pattern pattern_{i};");
        c.push_str(&said);
        let spans = tables(i, &p.automaton, &mut c);
        let _ = writeln!(defined, "constinit const rt::Pattern pattern_{i}{{{}sv, {spans}}};", string_literal(&p.text));
    }
    h.push_str("\n}  // namespace program\n");
    let _ = writeln!(c, "}}  // namespace\n\n{defined}\n}}  // namespace program");
    vec![Unit { path: format!("include/{HEADER}"), text: h }, Unit { path: "src/program/patterns.cpp".into(), text: c }]
}

/// The draws of a type whose values are what the claim leaves of all texts, as the statements of a function; `None` for
/// one that says nothing of patterns.
pub fn drawn(lir: &Lir, claim: ClaimId) -> Option<String> {
    let texts = lir.claim(claim).texts.as_ref()?;
    let (table, least) = (&texts.table, texts.least);
    let most = texts.most.map_or("std::nullopt".to_string(), |most| most.to_string());
    let mut out = String::new();
    let pattern = match lir.patterns.iter().position(|p| p.automaton == *table) {
        Some(at) => name(at as i128),
        None => {
            let spans = tables(claim.index(), table, &mut out);
            // A pattern refers to its tables, so they stay as long as it does.
            out = out.lines().map(|line| format!("static {line}\n")).collect();
            let _ = writeln!(out, "static constexpr rt::Pattern table{{\"\", {spans}}};");
            "table".into()
        }
    };
    Some(format!("{out}static rt::test::Walk walk{{{pattern}, {least}, {most}}};\nreturn walk.draw(g);"))
}

/// The arrays of one automaton, and what the pattern says of them. C++ has no array of nothing: a pattern that only the
/// empty text matches has no class and no step.
fn tables(i: usize, a: &Automaton, out: &mut String) -> String {
    let mut table = |ty: &str, name: &str, items: Vec<String>| {
        if items.is_empty() {
            return "{}".to_string();
        }
        let _ = writeln!(out, "constexpr {ty} {name}_{i}[] = {{{}}};", items.join(", "));
        format!("{name}_{i}")
    };
    let classes = a.classes.iter().map(|(first, last, class)| format!("{{{first:#x}, {last:#x}, {class}}}")).collect();
    [
        table("rt::CharClass", "classes", classes),
        table("std::uint16_t", "next", a.next.iter().flatten().map(u16::to_string).collect()),
        table("bool", "accept", a.accept.iter().map(bool::to_string).collect()),
    ]
    .join(", ")
}
