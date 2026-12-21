//! Seeded edits of every spec-lang text of the repository.
//!
//! Whatever a text is, the parser does not panic, every error stands inside
//! the text, it gives the same answer twice, and `parse_file` and `parse_all`
//! agree on whether it parses. Wherever its line breaks, comments and commas
//! are, a text that parses keeps the laws of the formatter.
//!
//! `src/bin/lark-diff` compares which texts parse with the reference grammar.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

mod support;

use spec_lang_syntax::lexer::lex;
use spec_lang_syntax::{parse_all, parse_file};
use support::{FILE, laws, texts};

/// Edited texts in each test.
const MUTANTS: usize = 2_000;

/// Words an edit may put in: each form of the grammar, its Unicode twins, and what no form has.
const WORDS: &[&str] = &[
    "(", ")", "[", "]", "{", "}", ",", ";", ":", ".", "=", "=>", "->", "@", "?", "|", "^", "²", "+", "-", "*", "/",
    "±", "..=", "..<", "==", "!=", "<", ">=", "∈", "∧", "∨", "¬", "⇒", "→", "≤", "×", "a", "Int", "1", "5µs", "0.5",
    "\"t\"", "re\"x\"", "if", "then", "else", "elseb", "match", "let", "var", "return", "assert", "for", "in", "while",
    "fail", "not", "and", "or", "implies", "where", "mod", "band", "own", "mut", "use", "pub", "machine", "foreign",
    "()", "{}", "// c\n", "%", "\"", "é", "'",
];

/// SplitMix64: the same edits on every machine.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// `src` with one token taken out, doubled, replaced, or followed by a word.
fn edit(src: &str, rng: &mut Rng) -> String {
    let toks = lex(FILE, src);
    let t = toks[rng.below(toks.len())];
    let (lo, hi) = (t.span.lo as usize, t.span.hi as usize);
    let word = WORDS[rng.below(WORDS.len())];
    let (before, it, after) = (&src[..lo], &src[lo..hi], &src[hi..]);
    match rng.below(6) {
        0 => format!("{before}{after}"),
        1 => format!("{before}{it} {it}{after}"),
        2 => format!("{before}{word}{after}"),
        _ => format!("{before}{it} {word} {after}"),
    }
}

/// `src` with other line breaks, comments and last commas.
fn lay_out(src: &str, rng: &mut Rng) -> String {
    const GAPS: [&str; 8] =
        [" ", "\n", "\n\n\n", " // after\n", "\n// line\n", "\n\n// apart\n\n", "// a\n// b\n", "\n  "];
    let every = 1 + rng.below(40);
    let mut out = String::new();
    let mut at = 0;
    for t in lex(FILE, src) {
        out.push_str(&src[at..t.span.lo as usize]);
        if rng.below(every) == 0 {
            out.push_str(GAPS[rng.below(GAPS.len())]);
        }
        at = t.span.hi as usize;
        let word = &src[t.span.lo as usize..at];
        if [")", "]"].contains(&word) && rng.below(every) == 0 {
            out.push(',');
        }
        out.push_str(word);
    }
    out + &src[at..]
}

#[test]
fn any_text_has_one_answer() {
    let texts = texts();
    let mut rng = Rng(7);
    let mut refused = 0;
    for (name, text) in texts.iter().cycle().take(MUTANTS) {
        let mut src = edit(text, &mut rng);
        for _ in 0..rng.below(3) {
            src = edit(&src, &mut rng);
        }
        let (tree, errors) = parse_all(FILE, &src);
        assert!((&tree, &errors) == (&parse_all(FILE, &src).0, &parse_all(FILE, &src).1), "{name}: two answers\n{src}");
        assert_eq!(parse_file(FILE, &src).err().as_ref(), errors.first(), "{name}: parse_file differs\n{src}");
        for s in errors.iter().flat_map(|e| e.edits.iter().map(|(span, _)| *span).chain([e.span])) {
            assert!(src.get(s.lo as usize..s.hi as usize).is_some(), "{name}: {s:?} is not in the text\n{src}");
        }
        refused += usize::from(!errors.is_empty());
    }
    // Most edits break a text; if none did, or all, this tested one half.
    assert!((MUTANTS / 2..MUTANTS).contains(&refused), "{refused} of {MUTANTS} edited texts do not parse");
}

#[test]
fn the_formatter_keeps_its_laws_whatever_the_layout() {
    let texts = texts();
    let mut rng = Rng(11);
    let mut kept = 0;
    for (name, text) in texts.iter().cycle().take(MUTANTS) {
        let src = lay_out(text, &mut rng);
        if parse_file(FILE, &src).is_ok() {
            laws(&src).unwrap_or_else(|broken| panic!("{name}: {broken}\n--- source\n{src}"));
            kept += 1;
        }
    }
    // `[,]` and the comma of `(a,)` in a call's place are the few that do not parse.
    assert!(kept > MUTANTS / 2, "{kept} of {MUTANTS} texts parse");
}
