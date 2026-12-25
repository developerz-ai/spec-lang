//! `sample.ts` holds every form the printer writes, laid out by `biome format`; the layout must agree with it.

#![allow(clippy::panic, clippy::expect_used)]

use super::typescript;

const SAMPLE: &str = include_str!("sample.ts");

/// Both texts where they first differ.
fn same(got: &str, want: &str) {
    for (i, (g, w)) in got.lines().zip(want.lines()).enumerate() {
        assert_eq!(g, w, "line {}", i + 1);
    }
    assert_eq!(got.lines().count(), want.lines().count());
}

#[test]
fn the_sample_is_laid_out_as_biome_does() {
    same(&typescript(SAMPLE).expect("the sample parses"), SAMPLE);
}

#[test]
fn indentation_in_the_text_says_nothing() {
    let flat: String = SAMPLE.lines().map(|l| format!("{}\n", l.trim_start())).collect();
    same(&typescript(&flat).expect("the sample parses"), SAMPLE);
}

#[test]
fn a_line_break_the_layout_makes_is_not_read_from_the_text() {
    let one_line = "const f = (a: bigint, b: bigint): readonly bigint[] => [a, b, a + b];\n";
    let broken = "const f = (a: bigint,\nb: bigint)\n: readonly bigint[] =>\n[a,\nb, a +\nb];\n";
    same(&typescript(broken).expect("it parses"), one_line);
}

#[test]
fn a_text_that_does_not_parse_is_refused_at_its_line() {
    for (text, line) in
        [("const a = ;\n", 1), ("const a = 1;\nf(a,, b);\n", 2), ("f();\nif (a) {\n  b();\n", 2), ("f(\n[a)", 2)]
    {
        let why = typescript(text).expect_err("it does not parse");
        assert!(why.contains(&format!("line {line}")), "{text:?}: {why}");
    }
}

#[test]
fn a_name_may_begin_with_any_letter() {
    let text = "const éc = ñ.größe;\n";
    same(&typescript(text).expect("it parses"), text);
}
