//! A form the interpreter does not run is refused at its own place: no value, no failure that `else` could handle.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_engine::{Halt, Interp};
use spec_lang_ir::num::{Num, Suffix, Word};
use spec_lang_ir::*;
use spec_lang_syntax::{FileId, Span};
use spec_lang_types::Checked;

const PROGRAM: &str = "type T(a: Int);\nstate n: Int = 0;\nrule r() = {\n  n = n + 1;\n}\n";

const fn at(lo: u32) -> Span {
    Span { file: FileId(1), lo, hi: lo + 1 }
}

/// Where each form stands, and where what is inside it does.
const HERE: Span = at(7);

fn expr(kind: ExprKind) -> Expr {
    Expr::new(kind, HERE)
}

fn one() -> Expr {
    Expr::new(ExprKind::Int(1), at(3))
}

fn call(callee: Callee) -> ExprKind {
    ExprKind::Call { callee, targs: Vec::new(), args: Args::default() }
}

fn is(pattern: Pattern, binds: &[&str]) -> ExprKind {
    let binds = binds.iter().map(|b| b.to_string()).collect();
    ExprKind::Is { value: Box::new(one()), pattern: Box::new(pattern), binds }
}

fn block(kind: StmtKind) -> Expr {
    let stmt = Stmt { kind, span: HERE };
    Expr::new(ExprKind::Block(Block { stmts: vec![stmt], span: at(1) }), at(1))
}

/// Each expression that is refused. A test per form would say no more than its name here.
fn expressions(state: StateId, ty: TypeId, rule: RuleId) -> Vec<Expr> {
    let half = Num { mant: 5, scale: 1, suffix: Suffix::None };
    let place = || Place { root: PlaceRoot::State(state), path: Vec::new(), span: HERE };
    let branches = || vec![Branch { name: None, value: one(), span: HERE }];
    let kinds = [
        ExprKind::Num(half),
        ExprKind::Quant(Box::new(one()), num::Dim::default()),
        ExprKind::Lit(Lit::Url("https://a.example".into())),
        call(Callee::Id),
        call(Callee::Token),
        call(Callee::Word(Word::U8)),
        call(Callee::OnType(Word::U8, OnType::Wrap)),
        ExprKind::TryCall(Box::new(one())),
        ExprKind::Around { x: Box::new(one()), by: Box::new(one()) },
        ExprKind::ArrayFill(Box::new(one())),
        ExprKind::Emit { event: EventId(0), args: Args::default() },
        ExprKind::Start { task: rule, args: Args::default() },
        ExprKind::All { branches: branches() },
        ExprKind::Race { branches: branches(), timeout: None },
        ExprKind::Liveness { trace: "t".into(), here: None, within: None, pred: Box::new(one()) },
        ExprKind::Borrow { mutable: true, place: place() },
        ExprKind::Take { name: "x".into(), how: Take::Move },
        ExprKind::Mint { ty, value: Box::new(one()) },
        ExprKind::Atomic { place: place(), op: AtomicOp::Load, args: Vec::new(), order: Order::Seq },
        ExprKind::Device { device: DeviceId(0), field: 0, op: DevOp::Read, value: None },
        ExprKind::DeviceWrites(DeviceId(0)),
        ExprKind::LiveValues { world: Box::new(one()), ty },
    ];
    let mut all: Vec<Expr> = kinds.into_iter().map(expr).collect();
    for e in &all {
        assert_ne!(e.kind.form(), "an expression", "{:?} is no refused form", e.kind);
    }

    let (lo, hi) = (Num { mant: 1, scale: 0, suffix: Suffix::None }, Num { mant: 5, scale: 0, suffix: Suffix::None });
    let patterns =
        [Pattern::Record { ty, args: Vec::new(), span: HERE }, Pattern::Range { lo, hi, inclusive: true, span: HERE }];
    for pattern in patterns {
        assert_ne!(pattern.form(), "a pattern");
        all.push(expr(is(pattern, &[])));
    }
    all.push(expr(is(Pattern::Bind("x".into()), &["x"])));

    let device = Place { root: PlaceRoot::Device(DeviceId(0)), path: Vec::new(), span: HERE };
    let statements = [
        StmtKind::MemberCall { place: place(), name: "clear".into(), args: Vec::new() },
        StmtKind::Match { scrutinee: one(), arms: Vec::new() },
    ];
    statements.iter().for_each(|s| assert_ne!(s.form(), "a statement"));
    all.extend(statements.into_iter().chain([StmtKind::Assign { place: device, value: one() }]).map(block));
    all
}

#[test]
fn a_form_nobody_runs_yet_is_refused_where_it_stands() {
    let prog = load_sources(vec![("m".into(), "m.slg".into(), PROGRAM.into())]).expect("a program");
    let checked = Checked::typed(prog).expect("types");
    let prog = &checked.prog;
    let ty = prog.types.iter().rposition(|t| t.info.name == "T").unwrap();
    let state = prog.states.iter().rposition(|s| s.info.name == "n").unwrap();
    let rule = prog.rules.iter().rposition(|r| r.info.name == "r").unwrap();
    let id = |i: usize| u32::try_from(i).unwrap();
    for e in expressions(StateId(id(state)), TypeId(id(ty)), RuleId(id(rule))) {
        let mut interp = Interp::new(&checked).unwrap_or_else(|_| panic!("a world"));
        match interp.eval_closed(&e) {
            Err(Halt::Fatal(d)) => {
                assert_eq!(d.code, "E-UNSUPPORTED", "{:?}: {}", e.kind, d.message);
                assert_eq!(d.span, Some(HERE), "{:?}: {}", e.kind, d.message);
            }
            Err(_) => panic!("{:?} ends another way", e.kind),
            Ok(_) => panic!("{:?} gives a value", e.kind),
        }
    }
}
