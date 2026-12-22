//! Values beyond `Int` and `Text`, from programs made by hand: `lir/vectors/values.tsv`, on parameters and on literals,
//! printed, built and run. It needs `cmake` and `c++`, as every printed project does.

#![allow(clippy::panic, clippy::expect_used)]

mod support;

use spec_lang_ir::FnId;
use spec_lang_ir::num::Word;
use spec_lang_lir::build::{func, int, lir, node, prim, text};
use spec_lang_lir::node::{Expected, Expr, ExprKind, Part};
use spec_lang_lir::program::Pattern;
use spec_lang_lir::values::{self, End};
use spec_lang_lir::{CaseTarget, Check, CheckKind, CheckWhat, LTy, Lir, Prim};
use spec_lang_world::Automaton;
use support::{Batch, field};

const VECTORS: &str = include_str!("../../lir/vectors/values.tsv");

/// Lines in one program: its checks are one file, which a compiler reads on one core.
const PART: usize = 300;

#[test]
fn every_line_of_the_vectors_holds_of_what_is_printed() {
    let lines: Vec<&str> = VECTORS.lines().collect();
    let parts: Vec<String> = lines.chunks(PART).map(|some| some.join("\n")).collect();
    let programs = parts.iter().map(|p| values::program(p).unwrap_or_else(|why| panic!("{why}")));
    hold("values", programs.enumerate().map(|(i, (lir, ends))| (format!("part{i}"), lir, ends)).collect());
}

/// Arithmetic on numbers under a name, what a declared type lets through, and arrays.
#[test]
fn a_value_keeps_its_name_and_its_claims() {
    let named = |name: &str, (lir, ends)| (name.to_string(), lir, ends);
    let programs = [
        named("named", values::named()),
        named("declared", values::declared().expect("its unit")),
        named("arrays", values::arrays()),
    ];
    hold("by_hand", programs.into());
}

/// What the printer writes in more than one way, by the types of the operands.
#[test]
fn an_operation_goes_by_the_types_of_its_operands() {
    let bool = |b| node(ExprKind::Bool(b), LTy::Bool);
    let word = |n| int(n, LTy::Word(Word::U8));
    let wrapped = |op, a, b| {
        prim(Prim::IntWrap, vec![prim(op, vec![a, b], LTy::Int), int(8, LTy::Int), bool(false)], LTy::Word(Word::U8))
    };
    let time = |n| int(n, LTy::Time);
    let cases = vec![
        (wrapped(Prim::IntSub, word(3), word(5)), word(254)),
        (wrapped(Prim::IntSub, word(3), int(5, LTy::Int)), word(254)),
        (wrapped(Prim::IntAdd, word(250), word(10)), word(4)),
        (prim(Prim::IntAdd, vec![time(40), int(2, LTy::Int)], LTy::Time), time(42)),
        (prim(Prim::IntAdd, vec![time(40), time(2)], LTy::Int), int(42, LTy::Int)),
        (prim(Prim::IntMod, vec![time(90), time(60)], LTy::Time), time(30)),
        (prim(Prim::IntMax, vec![time(90), time(60)], LTy::Time), time(90)),
        (prim(Prim::IntLt, vec![time(90), time(60)], LTy::Bool), bool(false)),
    ];
    let (lir, ends) = program(cases);
    hold("operands", vec![("operands".into(), lir, ends)]);
}

/// Each text against each pattern: the printed tables say what the automaton they are printed from says.
#[test]
fn a_text_matches_where_the_automaton_says_so() {
    // Ascending, as the indexes of the patterns are.
    let patterns = ["", "(ab|c){2,3}", "[a-z_][a-z0-9_]*", "a+", "a\\.\"b", "é|[α-ω]+", "😀*"];
    let texts =
        ["", "a", "aa", "ab", "abab", "abcab", "ababcab", "x_9", "9x", "a.\"b", "é", "éé", "αβγ", "😀😀", "a\n"];
    let regex = |i: usize| int(i as i128, LTy::Regex);
    let bool = |b| node(ExprKind::Bool(b), LTy::Bool);
    let compiled = patterns.map(|p| Automaton::compile(p).unwrap_or_else(|e| panic!("{p}: {e:?}")));
    let mut cases = Vec::new();
    let mut held = 0;
    for (i, automaton) in compiled.iter().enumerate() {
        for t in texts {
            let matches = automaton.matches(t);
            cases.push((prim(Prim::TextMatches, vec![text(t), regex(i)], LTy::Bool), bool(matches)));
            held += usize::from(matches);
        }
        let shown = node(ExprKind::Interp(vec![Part::Show(regex(i))]), LTy::Text);
        cases.push((shown, text(&format!("re\"{}\"", patterns[i]))));
    }
    assert_eq!(held, 17, "of some texts it holds, of others not");
    for (op, a, b, gives) in [(Prim::Eq, 1, 1, true), (Prim::Eq, 1, 2, false), (Prim::Ne, 1, 2, true)] {
        cases.push((prim(op, vec![regex(a), regex(b)], LTy::Bool), bool(gives)));
    }
    let (mut lir, ends) = program(cases);
    let of = |(text, automaton): (&str, Automaton)| Pattern { text: text.into(), automaton };
    lir.patterns = patterns.into_iter().zip(compiled).map(of).collect();
    hold("patterns", vec![("patterns".into(), lir, ends)]);
}

/// A program of expressions, each with the value it must give.
fn program(cases: Vec<(Expr, Expr)>) -> (Lir, Vec<End<'static>>) {
    let name = |i: usize| format!("f{i}");
    let (bodies, wants): (Vec<Expr>, Vec<Expr>) = cases.into_iter().unzip();
    let fns = bodies.into_iter().enumerate().map(|(i, body)| func(&name(i), Vec::new(), body)).collect();
    let mut lir = lir(fns, Vec::new());
    let mut ends = Vec::new();
    for (i, want) in wants.into_iter().enumerate() {
        let target = CaseTarget::Fn(FnId(i as u32));
        let what = CheckWhat::Case { target, args: Vec::new(), expect: Expected::Value(want) };
        let decl = format!("m.{}", name(i));
        ends.push(End { check: decl.clone(), stops: None, line: "" });
        lir.checks.push(Check { name: decl.clone(), module: "m".into(), kind: CheckKind::Case, decl, what });
    }
    (lir, ends)
}

/// Every check of the programs ends as it must.
fn hold(project: &str, programs: Vec<(String, Lir, Vec<End<'_>>)>) {
    let batch = Batch::built(project, &programs.iter().map(|(name, lir, _)| (name.clone(), lir)).collect::<Vec<_>>());
    let mut wrong = Vec::new();
    for (name, _, expected) in &programs {
        let (code, said, complaint) = batch.run(name, &[]);
        let ends: Vec<(&str, &str)> = said.lines().map(|l| (field(l, "check"), end(l))).collect();
        assert_eq!(ends.len(), expected.len(), "{name} ended with {code:?}: {said}{complaint}");
        for (e, (check, end)) in expected.iter().zip(ends) {
            assert_eq!(e.check, check);
            if e.stops.unwrap_or("pass") != end {
                wrong.push(format!("{check}: {}\n    ended with `{end}`", e.line));
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

/// `pass`, or the code a check stopped with.
fn end(line: &str) -> &str {
    if field(line, "status") == "pass" { "pass" } else { field(line, "code") }
}
