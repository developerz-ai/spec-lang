//! Values beyond `Int` and `Text`, from programs made by hand: what a printed program says of each line of
//! `lir/vectors/values.tsv`, on literals and on parameters, and what a declared type lets through.

#![allow(clippy::panic, clippy::unwrap_used)]

use spec_lang_emit_ruby::PRINTER;
use spec_lang_ir::num::{Currency, Dim, DimAtom, F64, Ratio, Word};
use spec_lang_ir::{FnId, LawId, Mentions, RuleId, TestId, TypeId};
use spec_lang_lir::build::{self, func, int, node, param, prim, text};
use spec_lang_lir::node::{Block, Expected, Expr, ExprKind, Part, Stmt, StmtKind};
use spec_lang_lir::program::{
    CaseTarget, Check, CheckKind, CheckWhat, Field, Law, Pattern, State, StateRole, Test, TypeDecl, TypeDef,
};
use spec_lang_lir::{DTy, Info, LTy, Lir, OutFile, Param, Prim, Printer, TestsMode, values};
use spec_lang_world::Automaton;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

const VECTORS: &str = include_str!("../../lir/vectors/values.tsv");

fn printed(lir: &Lir) -> Vec<OutFile> {
    PRINTER.tests(lir, &TestsMode::default()).unwrap_or_else(|ds| panic!("does not print: {ds:?}"))
}

/// The program printed into a folder of its own.
fn written(name: &str, lir: &Lir) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("emit-ruby-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    for file in printed(lir) {
        let path = dir.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.bytes).unwrap();
    }
    dir
}

/// What a script prints that reads each line `bin/test` gives as `check`.
fn ran(name: &str, lir: &Lir, options: &str, script: &str) -> String {
    let dir = written(name, lir);
    let read =
        format!(r#"IO.popen(["ruby", "-w", File.join(__dir__, "bin/test"), *%w[{options}]]).each_line do |line|"#);
    let script = format!("require \"json\"\n{read}\n  check = JSON.parse(line)\n  {script}\nend\n");
    std::fs::write(dir.join("read.rb"), script).unwrap();
    let ran = Command::new("ruby").arg(dir.join("read.rb")).output().unwrap();
    let complaints = String::from_utf8_lossy(&ran.stderr);
    assert!(complaints.is_empty(), "{complaints}");
    String::from_utf8_lossy(&ran.stdout).into_owned()
}

/// How each check of the program ends in Ruby: nothing for one that passes, else why it does not.
fn ends(name: &str, lir: &Lir) -> BTreeMap<String, String> {
    let said = ran(name, lir, "", r##"puts "#{check["check"]}\t#{check["why"].to_s.tr("\n\t", "  ")}""##);
    said.lines().filter_map(|line| line.split_once('\t')).map(|(check, why)| (check.into(), why.into())).collect()
}

/// Each check passes, or stops with the code that is meant.
fn holds(name: &str, lir: &Lir, expected: &[values::End<'_>]) {
    let ends = ends(name, lir);
    let right = |end: &values::End<'_>| {
        let said = ends.get(&end.check);
        said.is_some_and(|why| end.stops.map_or(why.is_empty(), |code| why.starts_with(&format!("{code}: "))))
    };
    let wrong: Vec<String> =
        expected.iter().filter(|e| !right(e)).map(|e| format!("{e:?}: {:?}", ends.get(&e.check))).collect();
    let first = wrong[..wrong.len().min(20)].join("\n");
    assert!(wrong.is_empty(), "{} of {} wrong:\n{first}", wrong.len(), expected.len());
    assert_eq!(ends.len(), expected.len());
}

#[test]
fn every_vector_holds_in_a_printed_program() {
    let (lir, expected) = values::program(VECTORS).unwrap_or_else(|why| panic!("{why}"));
    holds("vectors", &lir, &expected);
}

#[test]
fn numbers_with_a_name_are_computed_as_the_name_says() {
    let (lir, expected) = values::named();
    holds("named", &lir, &expected);
}

#[test]
fn a_declared_type_lets_its_values_through_and_no_other() {
    let (lir, expected) = values::declared().unwrap_or_else(|why| panic!("{why}"));
    holds("declared", &lir, &expected);
}

#[test]
fn bodies_end_as_they_say() {
    let (lir, expected) = values::bodies();
    holds("bodies", &lir, &expected);
}

#[test]
fn an_array_has_the_places_it_was_made_with() {
    let (lir, expected) = values::arrays();
    holds("arrays", &lir, &expected);
}

fn boxed(t: DTy) -> Box<DTy> {
    Box::new(t)
}

fn float(x: f64) -> Expr {
    node(ExprKind::Float(F64::new(x)), LTy::Float)
}

/// A check of a `fn` without parameters.
fn gives(at: u32, name: &str, x: Expr) -> Check {
    Check {
        name: format!("m.{name} case[0]"),
        module: "m".into(),
        kind: CheckKind::Case,
        decl: format!("m.{name}"),
        what: CheckWhat::Case { target: CaseTarget::Fn(FnId(at)), args: Vec::new(), expect: Expected::Value(x) },
    }
}

/// `Trip(at, cost: ..)`: the first type after `Option` and `Result`.
fn trip() -> TypeDecl {
    let field =
        |name: &str, ty: LTy, check: DTy| Field { name: name.into(), ty, check, default: None, labels: Vec::new() };
    let fields =
        vec![field("at", LTy::Time, DTy::Time), field("cost", LTy::Decimal { scale: 2 }, DTy::Decimal { scale: 2 })];
    TypeDecl {
        info: build::info("Trip"),
        builtin: false,
        recursive: false,
        layout: None,
        view_of: None,
        sentence: None,
        def: TypeDef::Record { fields },
    }
}

/// A number does not say what it is of: its type goes with it into a collection, a record and a refusal.
#[test]
fn a_value_shows_as_its_type_says_wherever_it_is() {
    const SECOND: i128 = 1_000_000_000;
    let time = |s: i128| int(s * SECOND, LTy::Time);
    let word = |n: i128| int(n, LTy::Word(Word::U8));
    let shown = |x: Expr| node(ExprKind::Interp(vec![Part::Lit("= ".into()), Part::Show(x)]), LTy::Text);
    let cents = int(1990, LTy::Decimal { scale: 2 });
    let made = ExprKind::Construct { ty: TypeId(2), tag: None, args: vec![Some(time(90)), Some(cents.clone())] };
    let pair = LTy::Tuple(vec![LTy::Int, LTy::Word(Word::U8)]);
    let map = LTy::map(LTy::Time, LTy::Int);
    let range = ExprKind::Range { lo: Box::new(time(1)), hi: Box::new(time(60)), inclusive: false };
    let of = |x: Expr| LTy::option(x.ty);
    let some = |x: Expr| node(ExprKind::Some(Box::new(x.clone())), of(x));
    let cases = [
        ("list", node(ExprKind::List(vec![time(1), time(120)]), LTy::list(LTy::Time)), "= [1s, 2min]"),
        ("option", some(word(7)), "= Some(7u8)"),
        ("tuple", node(ExprKind::Tuple(vec![int(7, LTy::Int), word(7)]), pair), "= (7, 7u8)"),
        ("map", node(ExprKind::MapOf(vec![(time(60), int(1, LTy::Int))]), map), "= Map(1min -> 1)"),
        ("range", node(range, LTy::range(LTy::Time)), "= 1s..<1min"),
        ("record", node(made, LTy::Named(TypeId(2))), "= Trip(90s, cost: 19.90)"),
        (
            "interval",
            node(
                ExprKind::Range { lo: Box::new(float(f64::NAN)), hi: Box::new(float(1.5)), inclusive: true },
                LTy::range(LTy::Float),
            ),
            "= nan..=1.5",
        ),
        ("floats", node(ExprKind::List(vec![float(1.0), float(f64::NAN)]), LTy::list(LTy::Float)), "= [1.0, nan]"),
    ];
    let fns = cases.iter().map(|(name, x, _)| func(name, Vec::new(), shown(x.clone()))).collect();
    let checks = (0..).zip(&cases).map(|(at, (name, _, want))| gives(at, name, text(want))).collect();
    let mut lir = Lir { checks, ..build::lir(fns, Vec::new()) };
    lir.types.push(trip());
    let ends = ends("shown", &lir);
    assert_eq!(ends.len(), cases.len());
    assert!(ends.values().all(String::is_empty), "{ends:?}");
}

fn body(stmts: Vec<Stmt>) -> Block {
    Block { stmts, ty: LTy::Unit, span: build::info("").span }
}

/// The digest of a check is of the lines a step gives, so a refusal and a reply go into it as their types show them.
#[test]
fn what_a_check_saw_is_digested_as_its_types_show_it() {
    let word = int(7, LTy::Word(Word::U8));
    let fail = ExprKind::Fail { name: "Late".into(), ty: None, args: vec![int(90, LTy::Time)] };
    let fns = vec![func("seven", Vec::new(), word.clone()), func("late", Vec::new(), node(fail, LTy::Int))];
    let call = |at: u32, ty: LTy| node(ExprKind::CallFn { func: FnId(at), args: Vec::new() }, ty);
    let step = |subject: Expr, expect: Expected| build::stmt(StmtKind::Expect { subject, expect });
    let steps = vec![
        step(call(0, LTy::Word(Word::U8)), Expected::Value(word)),
        step(call(1, LTy::Int), Expected::Fail { name: "Late".into(), args: Vec::new() }),
    ];
    let mut lir = build::lir(fns, Vec::new());
    lir.tests.push(Test {
        info: build::info("steps"),
        given: Vec::new(),
        params: Vec::new(),
        result: LTy::Unit,
        result_check: None,
        body: body(steps),
        mentions: Mentions::default(),
    });
    lir.checks.push(Check {
        name: "m.steps".into(),
        module: "m".into(),
        kind: CheckKind::Test,
        decl: "m.steps".into(),
        what: CheckWhat::Test(TestId(0)),
    });
    let said = ran("digested", &lir, "", r#"puts check["digest"]"#);
    // FNV-1a, 64 bits, of `7u8` and `fail Late(90ns)`, each with its line feed.
    assert_eq!(said.trim(), format!("{:016x}", fnv1a(b"7u8\nfail Late(90ns)\n")));
}

/// A reply in a trace too, which only the rule says the type of.
#[test]
fn a_step_of_a_trace_shows_its_reply_as_the_rule_declares_it() {
    let rule = build::rule("wait", Vec::new(), int(60_000_000_000, LTy::Time));
    let mut lir = build::lir(Vec::new(), vec![rule]);
    let traced = vec![RuleId(0)];
    lir.laws.push(Law {
        info: build::info("holds"),
        params: vec![param("t", LTy::Trace(traced.clone()), DTy::Trace(traced.clone()))],
        beside: None,
        trace: Some(0),
        given: Vec::new(),
        traced: traced.clone(),
        fires: Vec::new(),
        start_rules: Vec::new(),
        whole_decides: true,
        starts_under: Vec::new(),
        binds_stored: false,
        caused: traced,
        deadlines: Vec::new(),
        crash: false,
        calls_out: Vec::new(),
        timed: false,
        things: Vec::new(),
        ahead: false,
        horizon: None,
        prompt: false,
        body: node(ExprKind::Bool(true), LTy::Bool),
        mentions: Mentions::default(),
    });
    lir.checks.push(Check {
        name: "m.holds".into(),
        module: "m".into(),
        kind: CheckKind::Law,
        decl: "m.holds".into(),
        what: CheckWhat::Law(LawId(0)),
    });
    let said = ran("traced", &lir, "--traces 1 --steps 1", r#"puts check["digest"]"#);
    assert_eq!(said.trim(), format!("{:016x}", fnv1a(b"m.wait() -> Ok(1min)\n")));
}

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, b| (hash ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3))
}

/// `x in lo..=hi` of what Ruby has a Range of and of what it has none, by the value order: a NaN is past every number.
#[test]
fn a_range_of_any_ordered_type_holds_what_is_between_its_ends() {
    let truth = |b: bool| node(ExprKind::Bool(b), LTy::Bool);
    let range = |lo: Expr, hi: Expr, inclusive: bool| {
        let ty = LTy::range(lo.ty.clone());
        node(ExprKind::Range { lo: Box::new(lo), hi: Box::new(hi), inclusive }, ty)
    };
    let time = |n: i128| int(n, LTy::Time);
    let cases = [
        (range(float(0.0), float(1.0), true), float(1.0), true),
        (range(float(0.0), float(1.0), false), float(1.0), false),
        (range(float(0.0), float(1.0), true), float(f64::NAN), false),
        (range(float(0.0), float(f64::NAN), true), float(f64::NAN), true),
        (range(float(f64::NAN), float(1.0), true), float(0.5), false),
        (range(time(40), time(60), false), time(59), true),
        (range(time(40), time(60), false), time(60), false),
        (range(text("a"), text("b"), true), text("az"), true),
        (range(text("a"), text("b"), true), text("ba"), false),
    ];
    let name = |at: usize| format!("has_{at}");
    let has = |(r, x, _): &(Expr, Expr, bool)| prim(Prim::RangeHasOf, vec![r.clone(), x.clone()], LTy::Bool);
    let fns = cases.iter().enumerate().map(|(at, case)| func(&name(at), Vec::new(), has(case))).collect();
    let checks = (0..).zip(&cases).map(|(at, (.., want))| gives(at, &name(at as usize), truth(*want))).collect();
    let ends = ends("ranges", &Lir { checks, ..build::lir(fns, Vec::new()) });
    assert_eq!(ends.len(), cases.len());
    assert!(ends.values().all(String::is_empty), "{ends:?}");
}

/// A pattern is the compiler's table: a program matches what the interpreter does, code point by code point.
#[test]
fn a_pattern_takes_the_texts_its_table_takes() {
    let written = [r"[a-z]+(-[a-z]+)*", r"\u{1F600}?\d{2,3}", "a|bc|"];
    let texts = ["", "a", "bc", "abc", "a-b", "a-", "-a", "12", "😀12", "😀1", "1234", "é", "a\n", "٣٤"];
    let table = |p: &str| Pattern { text: p.into(), automaton: Automaton::compile(p).unwrap() };
    let mut patterns: Vec<Pattern> = written.map(table).into();
    patterns.sort_by(|a, b| a.text.cmp(&b.text));
    let (mut fns, mut checks) = (Vec::new(), Vec::new());
    for (i, p) in patterns.iter().enumerate() {
        let pattern = int(i as i128, LTy::Regex);
        for (k, t) in texts.iter().enumerate() {
            let name = format!("p{i}_t{k}");
            let truth = node(ExprKind::Bool(p.automaton.matches(t)), LTy::Bool);
            checks.push(gives(fns.len() as u32, &name, truth));
            fns.push(func(&name, Vec::new(), prim(Prim::TextMatches, vec![text(t), pattern.clone()], LTy::Bool)));
        }
        let name = format!("p{i}_shown");
        checks.push(gives(fns.len() as u32, &name, text(&format!("[re\"{}\"]", p.text))));
        let shown = Part::Show(node(ExprKind::List(vec![pattern]), LTy::list(LTy::Regex)));
        fns.push(func(&name, Vec::new(), node(ExprKind::Interp(vec![shown]), LTy::Text)));
    }
    let taken = patterns.iter().map(|p| texts.iter().filter(|t| p.automaton.matches(t)).count());
    assert_eq!(taken.collect::<Vec<_>>(), [4, 2, 3], "counted by hand");
    let count = checks.len();
    let ends = ends("patterns", &Lir { checks, patterns, ..build::lir(fns, Vec::new()) });
    assert_eq!(ends.len(), count);
    assert!(ends.values().all(String::is_empty), "{ends:?}");
}

/// `draws.lengths` of `src/corpus/draws-of-time`, whose digest is worked out there by a program of its own.
#[test]
fn a_seed_draws_the_lengths_of_time_that_it_draws_everywhere() {
    const MS: i128 = 1_000_000;
    const MIN: i128 = 60_000 * MS;
    let within = |lo: i128, hi: i128, inclusive: bool| DTy::Between { of: boxed(DTy::Time), lo, hi, inclusive };
    let types =
        [DTy::Time, DTy::Time, DTy::Named(TypeId(2)), within(-5 * MIN, 5 * MIN, false), within(10 * MS, 11 * MS, true)];
    let params = ["a", "b", "c", "d", "e"].iter().zip(types).map(|(name, t)| param(name, LTy::Time, t)).collect();
    let times = vec![-5 * MIN, 0, 10 * MS, 11 * MS, 5 * MIN, 60 * MIN];
    let mut lir = property("draws.lengths", params, Mentions { times, ..Mentions::default() });
    let def = TypeDef::Alias { of: within(0, 60 * MIN, true) };
    lir.types.push(TypeDecl {
        info: build::info("Wait"),
        builtin: false,
        recursive: false,
        layout: None,
        view_of: None,
        sentence: None,
        def,
    });
    let wait = DTy::Named(TypeId(2));
    let states = [
        ("next", DTy::Time, LTy::Time, int(0, LTy::Time)),
        ("waits", DTy::List(boxed(wait)), LTy::list(LTy::Time), node(ExprKind::List(Vec::new()), LTy::list(LTy::Time))),
        ("tries", DTy::Int, LTy::Int, int(0, LTy::Int)),
    ];
    for (name, check, ty, init) in states {
        let info = Info { qualified: format!("draws.{name}"), ..build::info(name) };
        lir.states.push(State { info, ty, check, init: Some(init), role: StateRole::Program, level: None });
    }
    let digests = include_str!("../../../corpus/draws-of-time/digests.tsv");
    let wanted = digests.lines().find_map(|l| l.strip_prefix("draws.lengths\t"));
    assert_eq!(Some(ran("lengths", &lir, "", r#"puts check["digest"]"#).trim()), wanted);
}

/// The first runs of `src/corpus/draws-of-numbers`, whose draws are worked out there by a program of its own: of each
/// property the parameters before the first `Decimal` without a scale, which no declared type of the LIR is.
#[test]
fn a_seed_draws_the_numbers_that_it_draws_everywhere() {
    let named = |at: u32| DTy::Named(TypeId(at));
    let decimal = |scale: u32| DTy::Decimal { scale };
    let money = |scale: u32, currency: &str| {
        let unit = DimAtom::Cur(Currency::named(currency).unwrap());
        DTy::Qty(boxed(decimal(scale)), Dim::product([(unit, 1)]).unwrap())
    };
    let usd = || money(2, "USD");
    let floats = |lo: f64, hi: f64, inclusive: bool| DTy::FloatRange {
        of: boxed(DTy::Float),
        lo: F64::new(lo),
        hi: F64::new(hi),
        inclusive,
    };
    let count = DTy::Range { lo: 1, hi: 99, inclusive: true };
    // The first two types are `Option` and `Result`. What stands beside a declared type is not looked at here.
    let (price, share, angle, line) = (named(2), named(3), named(4), named(5));
    let field = |(name, check): (&str, DTy)| Field {
        name: name.into(),
        ty: LTy::Int,
        check,
        default: None,
        labels: Vec::new(),
    };
    let types = || {
        let fields = [("price", usd()), ("rate", decimal(4)), ("share", named(3)), ("count", count.clone())].map(field);
        let price = DTy::Between { of: boxed(usd()), lo: 0, hi: 50_000, inclusive: true };
        [
            ("Price", TypeDef::Alias { of: price }),
            ("Share", TypeDef::Alias { of: floats(0.0, 1.0, true) }),
            ("Angle", TypeDef::Alias { of: floats(-180.0, 180.0, false) }),
            ("Line", TypeDef::Record { fields: fields.into() }),
        ]
    };
    let words = [Word::U8, Word::I8, Word::U32, Word::I64, Word::U64].map(DTy::Word);
    let map = DTy::Map(boxed(decimal(2)), boxed(usd()));
    let listing = include_str!("../../../corpus/draws-of-numbers/lines.txt");
    let draws = |name: &str, checks: Vec<DTy>, ints: &[i128], decimals: &[i128]| {
        let names = ["a", "b", "c", "d", "e", "n"];
        let names = if name == "lines_of_an_order" { &["a", "b", "xs", "m"][..] } else { &names[..] };
        let count = checks.len();
        let params = names.iter().zip(checks).map(|(name, check)| param(name, LTy::Int, check)).collect();
        let decimals = decimals.iter().map(|n| Ratio::new(*n, 1).unwrap()).collect();
        let mentions = Mentions { ints: ints.to_vec(), decimals, ..Mentions::default() };
        let mut lir = property(&format!("draws.{name}"), params, mentions);
        let declared = |(name, def)| TypeDecl {
            info: build::info(name),
            builtin: false,
            recursive: false,
            layout: None,
            view_of: None,
            sentence: None,
            def,
        };
        lir.types.extend(types().map(declared));
        let drawn = drawn(name, &lir, 4);
        for (run, drawn) in drawn.chunks(count).enumerate() {
            let head = format!("# draws.{name}, run {run}");
            let listed: Vec<&str> = listing.lines().skip_while(|l| *l != head).skip(1).take(count).collect();
            assert_eq!(drawn, listed, "{head}");
        }
        assert_eq!(drawn.len(), 4 * count, "{name}");
    };
    draws("amounts", vec![usd(), usd(), price, money(0, "JPY"), money(3, "BHD")], &[], &[0, 500]);
    draws("decimals", vec![decimal(2), decimal(2), decimal(0), decimal(6)], &[], &[]);
    draws("floats", vec![DTy::Float, DTy::Float, share.clone(), angle, share], &[], &[-180, 0, 1, 180]);
    draws("lines_of_an_order", vec![line.clone(), line.clone(), DTy::List(boxed(line)), map], &[1, 99], &[0, 1]);
    draws("words", [&words[..], &[DTy::Int]].concat(), &[-100, 9, 100, 200, 70_000], &[]);
}

/// The lines that go into the digests of the first runs of the program's properties.
fn drawn(name: &str, lir: &Lir, runs: usize) -> Vec<String> {
    let script = format!(
        r#"require "./test/checks"
Spec::Testing::Digest.prepend(Module.new {{ def line(text) = super.tap {{ warn text }} }})
Spec::Testing::Runner.run(%w[--jobs 1 --runs {runs}])"#
    );
    let out = Command::new("ruby").current_dir(written(name, lir)).args(["-e", &script]).output().unwrap();
    String::from_utf8_lossy(&out.stderr).lines().map(String::from).collect()
}

/// A program of one property that asks nothing of what it draws.
fn property(name: &str, params: Vec<Param>, mentions: Mentions) -> Lir {
    let mut lir = build::lir(Vec::new(), Vec::new());
    lir.tests.push(Test {
        info: Info { qualified: name.into(), ..build::info("any") },
        given: Vec::new(),
        params,
        result: LTy::Unit,
        result_check: None,
        body: body(Vec::new()),
        mentions,
    });
    lir.checks.push(Check {
        name: name.into(),
        module: "m".into(),
        kind: CheckKind::Property,
        decl: name.into(),
        what: CheckWhat::Property(TestId(0)),
    });
    lir
}

/// What no check can draw yet is refused where it is drawn, by name.
#[test]
fn a_generated_value_nobody_can_draw_is_refused() {
    let patterns = vec![param("t", LTy::list(LTy::Regex), DTy::List(boxed(DTy::Regex)))];
    let lir = property("m.any", patterns, Mentions::default());
    let refused = PRINTER.tests(&lir, &TestsMode::default()).err().unwrap_or_default();
    let said: Vec<(&str, &str)> = refused.iter().map(|d| (d.code, d.message.as_str())).collect();
    assert_eq!(said, [("E-UNSUPPORTED", "unsupported: Ruby: a generated Regex")]);
}

/// Nobody pays for a family of values that the program has none of.
#[test]
fn a_program_of_ints_has_no_other_family() {
    let lir = build::lir(vec![func("one", Vec::new(), int(1, LTy::Int))], Vec::new());
    let files: Vec<String> = printed(&lir).into_iter().map(|f| f.path).collect();
    for family in [
        "scalar", "rounding", "word", "decimal", "exact", "float", "bytes", "time", "identity", "unit", "array",
        "interval", "regex",
    ] {
        assert!(!files.contains(&format!("lib/spec/{family}.rb")), "{family}");
    }
}
