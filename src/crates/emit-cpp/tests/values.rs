//! Values beyond `Int` and `Text`, from programs made by hand: `lir/vectors/values.tsv`, on parameters and on literals,
//! printed, built and run. It needs `cmake` and `c++`, as every printed project does.

#![allow(clippy::panic, clippy::expect_used)]

mod support;

use spec_lang_ir::num::Word;
use spec_lang_ir::{FnId, Mentions, RuleId, TestId};
use spec_lang_lir::build::{block, func, info, int, lir, local, node, param, prim, rule, stmt, text};
use spec_lang_lir::node::{Block, Expected, Expr, ExprKind, Part, Pat, PatStep, StmtArm, StmtKind};
use spec_lang_lir::program::{Guard, GuardKind, Pattern, Refusal, Test};
use spec_lang_lir::values::{self, End};
use spec_lang_lir::{CaseTarget, Check, CheckKind, CheckWhat, DTy, LTy, Lir, Prim};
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

/// Arithmetic on numbers under a name, what a declared type lets through, arrays; and what bodies and their conditions do.
#[test]
fn a_program_ends_as_it_was_worked_out_by_hand() {
    let named = |name: &str, (lir, ends)| (name.to_string(), lir, ends);
    let programs = [
        named("named", values::named()),
        named("declared", values::declared().expect("its unit")),
        named("arrays", values::arrays()),
        named("bodies", values::bodies()),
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

/// `match 3 { 0 => { return 10; } _ => { return 20; } }`: the arm that takes what no other took runs.
#[test]
fn a_match_of_statements_ends_in_its_last_arm() {
    let n = |n| int(n, LTy::Int);
    let arm = |steps, gives| {
        let give = stmt(StmtKind::Return(Some(gives)));
        StmtArm { pat: Pat { steps }, body: Block { span: give.span, stmts: vec![give], ty: LTy::Int } }
    };
    let arms = vec![arm(vec![PatStep::Equals { path: Vec::new(), value: n(0) }], n(10)), arm(Vec::new(), n(20))];
    let body = block(vec![stmt(StmtKind::Match { scrutinee: n(3), arms })], LTy::Int);
    let (lir, ends) = program(vec![(body, n(20))]);
    hold("arms", vec![("arms".into(), lir, ends)]);
}

/// The first condition that says no ends the call: access, the edge of a flow, the guards of the program.
#[test]
fn a_call_is_asked_in_one_order() {
    let is = |name: &str| local(name, LTy::Bool);
    let guard = |name: &str, kind: GuardKind| {
        let error = Refusal { name: format!("No{name}"), ty: None, args: Vec::new() };
        Guard { cond: is(name), error, kind, span: is(name).span, via: Default::default() }
    };
    let names = ["access", "edge", "guard"];
    let params = names.map(|n| param(n, LTy::Bool, DTy::Bool)).into();
    let mut asked = rule("asked", params, node(ExprKind::Bool(true), LTy::Bool));
    // Written in another order than they are asked in.
    asked.guards =
        vec![guard("guard", GuardKind::Guard), guard("edge", GuardKind::Edge), guard("access", GuardKind::Access)];
    let mut lir = lir(Vec::new(), vec![asked]);
    let mut ends = Vec::new();
    // Each row says no from one condition on.
    for (row, first) in (0..=names.len()).enumerate() {
        let args = (0..names.len()).map(|i| Some(node(ExprKind::Bool(i < first), LTy::Bool))).collect();
        let expect = match names.get(first) {
            Some(name) => Expected::Fail { name: format!("No{name}"), args: Vec::new() },
            None => Expected::Value(node(ExprKind::Bool(true), LTy::Bool)),
        };
        let subject = node(ExprKind::CallRule { rule: RuleId(0), args }, LTy::Bool);
        let step = stmt(StmtKind::Expect { subject, expect });
        let body = Block { span: step.span, stmts: vec![step], ty: LTy::Unit };
        let own = format!("no_{row}");
        let test = Test {
            info: info(&own),
            params: Vec::new(),
            result: LTy::Unit,
            result_check: None,
            given: Vec::new(),
            mentions: Mentions::default(),
            body,
        };
        lir.tests.push(test);
        let (name, what) = (format!("m.{own}"), CheckWhat::Test(TestId(row as u32)));
        ends.push(End { check: name.clone(), stops: None, line: "" });
        lir.checks.push(Check { decl: name.clone(), name, module: "m".into(), kind: CheckKind::Test, what });
    }
    hold("asked", vec![("asked".into(), lir, ends)]);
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
