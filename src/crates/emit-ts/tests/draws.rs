//! What a check draws of the types that no source lowers to yet, from programs made by hand: the values are those of the
//! corpus program of the same name, whose digests come from a program that shares no code with any side.

#![allow(clippy::panic, clippy::expect_used)]

mod support;

use spec_lang_ir::{Mentions, ModuleId, TestId, TypeId};
use spec_lang_lir::build::{self, int, local, node, param, prim, stmt};
use spec_lang_lir::node::*;
use spec_lang_lir::program::*;
use spec_lang_lir::{DTy, LTy, Lir, Prim};
use spec_lang_wire::Json;
use std::collections::BTreeMap;
use support::{bun, lines, project};

const MS: i128 = 1_000_000;
const MIN: i128 = 60_000 * MS;
const HOUR: i128 = 60 * MIN;

/// `type Wait = 0s..=1h;`
const WAIT: TypeId = TypeId(2);
/// `type Job(at: Time, wait: Wait, tries: Int);`
const JOB: TypeId = TypeId(3);

fn between(lo: i128, hi: i128, inclusive: bool) -> DTy {
    DTy::Between { of: Box::new(DTy::Time), lo, hi, inclusive }
}

fn info(name: &str) -> Info {
    Info { qualified: format!("draws.{name}"), ..build::info(name) }
}

/// `test name(..) = { assert a == a; }`
fn property(lir: &mut Lir, name: &str, params: Vec<Param>, times: Vec<i128>) {
    let a = || local("a", params[0].ty.clone());
    let same = stmt(StmtKind::Assert(prim(Prim::Eq, vec![a(), a()], LTy::Bool)));
    let body = Block { stmts: vec![same], ty: LTy::Unit, span: info(name).span };
    let id = TestId(lir.tests.len() as u32);
    lir.tests.push(Test {
        info: info(name),
        params,
        result: LTy::Unit,
        result_check: None,
        given: Vec::new(),
        body,
        mentions: Mentions { times, ..Mentions::default() },
    });
    lir.checks.push(Check {
        name: format!("draws.{name}"),
        module: "draws".into(),
        kind: CheckKind::Property,
        decl: format!("draws.{name}"),
        what: CheckWhat::Property(id),
    });
}

/// `src/corpus/draws-of-time/draws.slg`: its types, its states and two of its properties.
fn draws_of_time() -> Lir {
    let mut lir = build::lir(Vec::new(), Vec::new());
    let field =
        |(name, ty, check): (&str, LTy, DTy)| Field { name: name.into(), ty, check, default: None, labels: Vec::new() };
    let job =
        [("at", LTy::Time, DTy::Time), ("wait", LTy::Time, DTy::Named(WAIT)), ("tries", LTy::Int, DTy::Int)].map(field);
    let wait = TypeDef::Alias { of: between(0, HOUR, true) };
    for (name, def) in [("Wait", wait), ("Job", TypeDef::Record { fields: job.into() })] {
        lir.types.push(TypeDecl { info: info(name), builtin: false, recursive: false, def });
    }
    let list = LTy::list(LTy::Time);
    let list_of = |id| DTy::List(Box::new(DTy::Named(id)));
    for (name, ty, check, init) in [
        ("next", LTy::Time, DTy::Time, int(0, LTy::Time)),
        ("waits", list.clone(), list_of(WAIT), node(ExprKind::List(Vec::new()), list)),
        ("tries", LTy::Int, DTy::Int, int(0, LTy::Int)),
    ] {
        let role = StateRole::Program;
        lir.states.push(State { info: info(name), ty, check, init: Some(init), role, level: None });
    }
    let time = |name: &str| param(name, LTy::Time, DTy::Time);
    let ranged = |name: &str, check| param(name, LTy::Time, check);
    let lengths = vec![
        time("a"),
        time("b"),
        ranged("c", DTy::Named(WAIT)),
        ranged("d", between(-5 * MIN, 5 * MIN, false)),
        ranged("e", between(10 * MS, 11 * MS, true)),
    ];
    property(&mut lir, "lengths", lengths, vec![-5 * MIN, 0, 10 * MS, 11 * MS, 5 * MIN, HOUR]);
    let job = |name: &str| param(name, LTy::Named(JOB), DTy::Named(JOB));
    let jobs = vec![job("a"), job("b"), param("xs", LTy::list(LTy::Named(JOB)), list_of(JOB))];
    property(&mut lir, "jobs", jobs, vec![0, HOUR]);
    lir.modules[1].name = "draws".into();
    assert_eq!(lir.modules[1].id, ModuleId(1));
    lir
}

#[test]
fn a_time_is_drawn_as_everybody_draws_it() {
    let wanted: BTreeMap<&str, &str> = include_str!("../../../corpus/draws-of-time/digests.tsv")
        .lines()
        .map(|l| l.split_once('\t').expect("a check and its digest"))
        .collect();
    let said = lines(&bun(&project("draws-of-time", &draws_of_time()), &["test/run.ts"]));
    assert_eq!(said.len(), 2);
    for line in said {
        let check = Json::parse(&line).expect("JSON");
        let field = |f: &str| check.get(f).and_then(Json::as_str).unwrap_or("");
        assert_eq!(wanted.get(field("check")).copied(), Some(field("digest")), "{line}");
    }
}
