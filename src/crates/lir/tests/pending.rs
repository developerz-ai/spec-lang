//! Each form that a printer may not have yet is found where it stands, under one name.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_ir::num::{Dim, F64, Word};
use spec_lang_ir::{
    Brand, EngineOp, EventId, FlowId, FnId, HandlerId, Level, Mentions, RuleId, RuleKind, StateId, TestId, TypeId,
};
use spec_lang_lir::build::*;
use spec_lang_lir::eval::{Halt, Machine};
use spec_lang_lir::facts::Facts;
use spec_lang_lir::manifest::{Note, NoteArg, NoteValue};
use spec_lang_lir::node::*;
use spec_lang_lir::pending::{self, Form};
use spec_lang_lir::print::{json, text as as_text};
use spec_lang_lir::program::*;
use spec_lang_lir::{DTy, LTy, Prim};
use spec_lang_syntax::Span;

macro_rules! forms {
    ($($form:ident,)*) => { &[$((stringify!($form), pending::$form),)*] };
}

const FORMS: &[(&str, Form)] = forms![
    times,
    decimals,
    words,
    ids,
    dates,
    urls,
    tokens,
    regexes,
    floats,
    bytes,
    data,
    units,
    ranges,
    ranged,
    unrounded,
    large_arrays,
    sized,
    functions,
    try_calls,
    projections,
    casts,
    steps,
    awaits,
    compared_worlds,
    views,
    engine,
    run_facts,
    steps_on_behalf,
    liveness,
    conversions,
    passes,
    match_statements,
    array_places,
    record_patterns,
    error_patterns,
    range_patterns,
    bit_prims,
    shifts,
    rounding,
    splits,
    exact_prims,
    float_prims,
    clamps,
    rates,
    bytes_prims,
    date_prims,
    url_prims,
    array_prims,
    atomics,
    matches_prim,
    range_has,
    data_field,
    step_time,
    map_entries,
    places,
    notes,
    contracts,
    access,
    edges,
    guard_data,
    replays,
    memos,
    kernel,
    devices,
    ledgers,
    replicated,
    given_places,
    given_joins,
    given_calls,
    law_starts,
    value_laws,
    planned_faults,
    laws,
    operations,
    note_values,
];

/// The names of the forms the program holds. Whatever reads a program takes each of them.
fn named(lir: &Lir) -> Vec<&'static str> {
    assert_eq!(Facts::of(lir).fns.len(), lir.fns.len());
    assert!(json::program(lir).to_string().starts_with('{') && !as_text::program(lir).is_empty());
    let found = FORMS.iter().map(|(name, form)| (*name, form(lir)));
    let found = found.filter(|(_, ds)| !ds.is_empty());
    found
        .map(|(name, ds)| {
            assert!(ds.iter().all(|d| d.code == "E-UNSUPPORTED"), "{name}: {ds:?}");
            name
        })
        .collect()
}

fn gives(body: Expr) -> Lir {
    lir(vec![func("f", Vec::new(), body)], Vec::new())
}

fn one() -> Box<Expr> {
    Box::new(int(1, LTy::Int))
}

/// Which form refuses a node of this kind. A new kind of node does not compile until it has one or none.
fn form_of(e: &ExprKind) -> Option<&'static str> {
    match e {
        ExprKind::Float(_) => Some("floats"),
        ExprKind::Bytes(_) => Some("bytes"),
        ExprKind::TryCall(_) => Some("try_calls"),
        ExprKind::Project { .. } => Some("projections"),
        ExprKind::Step { .. } | ExprKind::Look { .. } | ExprKind::All { .. } | ExprKind::Race { .. } => Some("steps"),
        ExprKind::Await { .. } => Some("awaits"),
        ExprKind::Cast(_) => Some("casts"),
        ExprKind::Engine { .. } | ExprKind::Emit { .. } | ExprKind::Start { .. } => Some("engine"),
        ExprKind::Liveness { .. } => Some("liveness"),
        ExprKind::ToData(_) | ExprKind::FromData { .. } => Some("conversions"),
        ExprKind::Iter { .. } => Some("passes"),
        ExprKind::Unit
        | ExprKind::Bool(_)
        | ExprKind::Int(_)
        | ExprKind::Text(_)
        | ExprKind::Interp(_)
        | ExprKind::Local(_)
        | ExprKind::Const(_)
        | ExprKind::State(_)
        | ExprKind::Variant { .. }
        | ExprKind::Some(_)
        | ExprKind::None
        | ExprKind::Construct { .. }
        | ExprKind::CallFn { .. }
        | ExprKind::CallRule { .. }
        | ExprKind::Effect { .. }
        | ExprKind::EffectRead { .. }
        | ExprKind::Prim { .. }
        | ExprKind::Lambda(_)
        | ExprKind::CallLambda { .. }
        | ExprKind::Field { .. }
        | ExprKind::VariantField { .. }
        | ExprKind::WorldState { .. }
        | ExprKind::EventArg { .. }
        | ExprKind::With { .. }
        | ExprKind::Is { .. }
        | ExprKind::If { .. }
        | ExprKind::Logic { .. }
        | ExprKind::Compare { .. }
        | ExprKind::Else { .. }
        | ExprKind::Fail { .. }
        | ExprKind::Match { .. }
        | ExprKind::Block(_)
        | ExprKind::Hole(_)
        | ExprKind::Tuple(_)
        | ExprKind::List(_)
        | ExprKind::SetOf(_)
        | ExprKind::MapOf(_)
        | ExprKind::Range { .. } => None,
    }
}

/// One node of each kind that a form refuses, with the type that names no other form.
fn nodes() -> Vec<Expr> {
    let list = || Box::new(node(ExprKind::List(vec![*one()]), LTy::list(LTy::Int)));
    let typed = [
        (ExprKind::Float(F64::new(0.5)), LTy::Float),
        (ExprKind::Bytes(vec![7]), LTy::Bytes),
        (ExprKind::ToData(one()), LTy::Data),
        (ExprKind::FromData { value: Box::new(local("x", LTy::Data)), to: DTy::Int }, LTy::Int),
    ];
    let of_int = [
        ExprKind::TryCall(one()),
        ExprKind::Project { value: one(), path: Vec::new() },
        ExprKind::Cast(one()),
        ExprKind::Emit { event: EventId(0), args: Vec::new() },
        ExprKind::Start { task: RuleId(0), args: Vec::new() },
        ExprKind::Step { site: 0, call: one() },
        ExprKind::Await { site: 0, task: RuleId(0), start: one() },
        ExprKind::Look { site: 0, value: one() },
        ExprKind::All { site: 0, branches: vec![*one()] },
        ExprKind::Race { site: 0, branches: vec![*one()], timeout: Some(one()) },
        ExprKind::Engine { op: EngineOp::ALL[0], args: vec![*one()] },
        ExprKind::Liveness { trace: one(), here: None, within: None, pred: one() },
        ExprKind::Iter { source: list(), stages: vec![Stage::Take(*one())], sink: Sink::Count },
    ];
    let of_int = of_int.into_iter().map(|k| (k, LTy::Int));
    typed.into_iter().chain(of_int).map(|(k, ty)| node(k, ty)).collect()
}

#[test]
fn a_node_is_named_by_its_form() {
    for e in nodes() {
        let form = form_of(&e.kind).unwrap();
        // The type of the node is a form of its own.
        let ty = if e.ty == LTy::Data || matches!(e.kind, ExprKind::FromData { .. }) { Some("data") } else { None };
        let mut want: Vec<&str> = ty.into_iter().chain([form]).collect();
        want.dedup();
        let what = pending::name(&e.kind);
        let emits = matches!(e.kind, ExprKind::Emit { .. });
        let mut lir = gives(e);
        lir.rules.push(rule("r", Vec::new(), *one()));
        if emits {
            lir.events.push(event());
            want.push("kernel");
        }
        assert_eq!(named(&lir), want, "{what}");
    }
}

/// What a task asks of its run, and a step that is done for whoever called it, have a form beside that of their node.
#[test]
fn a_node_of_a_run_is_named_by_its_own_form() {
    for op in [EngineOp::RunAttempt, EngineOp::RunDue, EngineOp::RunKey] {
        let lir = gives(node(ExprKind::Engine { op, args: Vec::new() }, LTy::Int));
        assert_eq!(named(&lir), ["engine", "run_facts"], "{op:?}");
    }
    let call = node(ExprKind::CallRule { rule: RuleId(0), args: Vec::new() }, LTy::Int);
    let mut lir = gives(node(ExprKind::Step { site: 0, call: Box::new(call) }, LTy::Int));
    lir.rules.push(rule("r", Vec::new(), *one()));
    assert_eq!(named(&lir), ["steps"]);
    lir.rules[0].on_behalf = Some(RuleId(0));
    assert_eq!(named(&lir), ["steps", "steps_on_behalf"]);
}

/// The evaluator answers a node it does not have, or a step where no run is, at its place, and never with a value.
#[test]
fn a_node_the_evaluator_does_not_have_is_refused() {
    let has = |e: &Expr| {
        use ExprKind::{Bytes, Cast, Float, Liveness, Look, Project, TryCall};
        matches!(e.kind, Bytes(_) | Cast(_) | Float(_) | Liveness { .. } | Project { .. } | Look { .. } | TryCall(_))
    };
    for e in nodes().into_iter().filter(|e| !has(e)) {
        let what = pending::name(&e.kind);
        let is_of_a_run = matches!(form_of(&e.kind), Some("steps" | "awaits"));
        let code = if is_of_a_run { "E-RUNTIME" } else { "E-UNSUPPORTED" };
        let lir = gives(node(e.kind, LTy::Int));
        let Ok(mut m) = Machine::new(&lir) else { panic!("no machine for {what}") };
        match m.call_fn(FnId(0), Vec::new()) {
            Err(Halt::Fatal(d)) => assert_eq!(d.code, code, "{what}: {}", d.message),
            Err(_) => panic!("{what} fails"),
            Ok(_) => panic!("{what} gives a value"),
        }
    }
}

#[test]
fn a_type_is_named_by_its_form() {
    let int = || Box::new(LTy::Int);
    let of = |t: DTy| Box::new(t);
    let plain = [
        ("times", LTy::Time, DTy::Time),
        ("decimals", LTy::Decimal { scale: 2 }, DTy::Decimal { scale: 2 }),
        ("words", LTy::Word(Word::U8), DTy::Word(Word::U8)),
        ("ids", LTy::Id(Brand::Name("Order".into())), DTy::Id(Brand::Name("Order".into()))),
        ("dates", LTy::Date, DTy::Date),
        ("urls", LTy::Url, DTy::Url),
        ("tokens", LTy::Token, DTy::Token),
        ("regexes", LTy::Regex, DTy::Regex),
        ("floats", LTy::Float, DTy::Float),
        ("bytes", LTy::Bytes, DTy::Bytes),
        ("data", LTy::Data, DTy::Data),
        ("units", LTy::Qty(int(), Dim::default()), DTy::Qty(of(DTy::Int), Dim::default())),
        ("ranged", LTy::Int, DTy::Between { of: of(DTy::Int), lo: 0, hi: 9, inclusive: true }),
        ("sized", LTy::Text, DTy::Len { of: of(DTy::Text), lo: 1, hi: 5 }),
        ("functions", LTy::Func(vec![LTy::Int], int()), DTy::Func(vec![LTy::Int], int())),
        // Inside another type, it is the same form.
        ("times", LTy::list(LTy::Time), DTy::List(of(DTy::Time))),
    ];
    for (form, ty, check) in plain {
        let f = func("f", vec![param("x", ty, check)], *one());
        assert_eq!(named(&lir(vec![f], Vec::new())), [form]);
    }
    let keeps = func("f", vec![param("x", LTy::Exact, DTy::Exact)], *one());
    assert_eq!(named(&lir(vec![keeps], Vec::new())), ["decimals", "unrounded"]);
    let range = |of: LTy| gives(node(ExprKind::Range { lo: one(), hi: one(), inclusive: true }, LTy::range(of)));
    assert_eq!(named(&range(LTy::Text)), ["ranges"]);
    assert!(named(&range(LTy::Int)).is_empty());
}

/// Every printer has the primitives up to `step.after`; each after it has one form, so a printer that lacks it says so.
#[test]
fn a_primitive_is_named_by_one_form() {
    let made = Prim::ALL.iter().position(|p| *p == Prim::StepAfter).unwrap();
    for (i, p) in Prim::ALL.iter().enumerate() {
        let found = named(&gives(prim(*p, vec![*one()], LTy::Int)));
        assert_eq!(found.len(), usize::from(i > made), "{}: {found:?}", p.name());
    }
}

#[test]
fn a_statement_or_a_pattern_is_named_by_its_form() {
    let of = |s: Stmt| gives(block(vec![s], LTy::Unit));
    let scrutinee = int(1, LTy::Int);
    let arm = StmtArm { pat: Pat::default(), body: Block { stmts: Vec::new(), ty: LTy::Unit, span: scrutinee.span } };
    assert_eq!(named(&of(stmt(StmtKind::Match { scrutinee, arms: vec![arm] }))), ["match_statements"]);

    let place = Place {
        root: PlaceRoot::Local("xs".into()),
        path: vec![PlaceStep::ArrayIndex(*one())],
        ty: LTy::Int,
        check: None,
        trusted: false,
        key: None,
        around: Vec::new(),
    };
    assert_eq!(named(&of(stmt(StmtKind::Assign { place, value: *one() }))), ["array_places"]);

    let is = |step: PatStep| gives(node(ExprKind::Is { value: one(), pat: Pat { steps: vec![step] } }, LTy::Bool));
    let field = PathStep::Field { ty: TypeId(0), index: 0 };
    assert_eq!(named(&is(PatStep::Equals { path: vec![field], value: *one() })), ["record_patterns"]);
    let within = PatStep::Within { path: Vec::new(), lo: *one(), hi: *one(), inclusive: true, by: Prim::IntLe };
    assert_eq!(named(&is(within)), ["range_patterns"]);
    assert_eq!(named(&is(PatStep::Error { path: Vec::new(), name: "Late".into() })), ["error_patterns"]);
}

/// A program with a type, a state, a `fn`, a rule, a test, a law, a handler and an app, and nothing in it that waits
/// for a printer.
fn plain() -> Lir {
    let mut l = lir(vec![func("f", vec![param("x", LTy::Int, DTy::Int)], *one())], vec![rule("r", Vec::new(), *one())]);
    let field = Field { name: "n".into(), ty: LTy::Int, check: DTy::Int, default: None, labels: Vec::new() };
    let def = TypeDef::Record { fields: vec![field] };
    l.types.push(TypeDecl {
        info: info("T"),
        builtin: false,
        recursive: false,
        layout: None,
        view_of: None,
        sentence: None,
        def,
    });
    l.states.push(State {
        info: info("n"),
        ty: LTy::Int,
        check: DTy::Int,
        init: Some(*one()),
        role: StateRole::Program,
        level: None,
    });
    let body = Block { stmts: Vec::new(), ty: LTy::Unit, span: one().span };
    let given = vec![Given::Place { place: whole(), value: *one() }];
    l.tests.push(Test {
        info: info("t"),
        params: Vec::new(),
        given,
        body,
        result: LTy::Unit,
        result_check: None,
        mentions: Mentions::default(),
    });
    l.laws.push(Law {
        info: info("l"),
        params: Vec::new(),
        trace: Some(0),
        beside: None,
        given: Vec::new(),
        traced: vec![RuleId(0)],
        fires: Vec::new(),
        start_rules: vec![RuleId(0)],
        whole_decides: false,
        starts_under: Vec::new(),
        binds_stored: false,
        caused: vec![RuleId(0)],
        deadlines: Vec::new(),
        crash: false,
        calls_out: Vec::new(),
        timed: false,
        things: Vec::new(),
        ahead: false,
        horizon: None,
        prompt: false,
        mentions: Mentions::default(),
        body: *one(),
    });
    l.handlers.push(Handler {
        name: "h".into(),
        library: "lib".into(),
        labels: Vec::new(),
        ops: vec![HandlerOp {
            name: "op".into(),
            kind: OpKind::Rule,
            params: Some(Vec::new()),
            result: LTy::Int,
            uses: Vec::new(),
            fails: None,
            open: false,
            native: None,
            span: one().span,
        }],
        pretend: None,
    });
    let call = ExprKind::Effect { handler: HandlerId(0), op: 0, name: "h.op".into(), args: Vec::new() };
    l.fns.push(func("calls", Vec::new(), node(call, LTy::Int)));
    l
}

/// The state `n`, whole.
fn whole() -> Place {
    Place {
        root: PlaceRoot::State(StateId(0)),
        path: Vec::new(),
        ty: LTy::Int,
        check: Some(DTy::Int),
        trusted: false,
        key: None,
        around: Vec::new(),
    }
}

fn guard(kind: GuardKind, args: Vec<Expr>) -> Guard {
    let error = Refusal { name: "No".into(), ty: None, args };
    Guard { cond: node(ExprKind::Bool(true), LTy::Bool), error, kind, span: one().span, via: Via::default() }
}

fn contract() -> Contract {
    Contract { cond: node(ExprKind::Bool(true), LTy::Bool), span: one().span, text: "true".into() }
}

fn task() -> Task {
    Task { retry: Vec::new() }
}

fn event() -> Event {
    Event { info: info("e"), params: Vec::new(), listeners: Vec::new() }
}

fn flow() -> Flow {
    let span = one().span;
    let edges = vec![Edge { from: 0, to: 1, via: None, by: None, after: Some(5), span }];
    Flow { info: info("w"), records: vec![TypeId(2)], field: 0, edges }
}

fn kernel() -> Kernel {
    Kernel {
        now: StateId(0),
        counters: StateId(0),
        queue: StateId(0),
        item: TypeId(2),
        waits: Vec::new(),
        ready: FnId(0),
        who: FnId(0),
        unfinished: FnId(0),
        take: RuleId(0),
        due: FnId(0),
        falls: Vec::new(),
        timers: Vec::new(),
        set: RuleId(0),
        forget: RuleId(0),
        crash: None,
        runs: Vec::new(),
        entry: TypeId(2),
        sites: Vec::new(),
        since: Vec::new(),
        index: None,
    }
}

#[test]
fn what_a_declaration_has_is_named_by_its_form() {
    type Change = fn(&mut Lir);
    let changes: &[(&str, Change)] = &[
        ("places", |l| l.rules[0].info.place = Some("isr".into())),
        ("notes", |l| {
            l.fns[0].info.notes.push(Note { library: "lib".into(), name: "n".into(), args: Vec::new() });
        }),
        ("contracts", |l| l.fns[0].pre.push(contract())),
        ("contracts", |l| l.rules[0].post.push(contract())),
        ("access", |l| l.rules[0].guards.push(guard(GuardKind::Access, Vec::new()))),
        ("access", |l| l.fns[0].guards.push(guard(GuardKind::Access, Vec::new()))),
        ("edges", |l| l.rules[0].guards.push(guard(GuardKind::Edge, Vec::new()))),
        ("guard_data", |l| l.rules[0].guards.push(guard(GuardKind::Guard, vec![*one()]))),
        ("replays", |l| l.rules[0].replay = Some(Replay { key: *one() })),
        ("memos", |l| l.fns[0].memo = Some(8)),
        ("kernel", |l| l.events.push(event())),
        ("kernel", |l| l.flows.push(flow())),
        ("kernel", |l| (l.rules[0].kind, l.rules[0].task) = (RuleKind::Task, Some(task()))),
        ("kernel", |l| l.kernel = Some(kernel())),
        ("devices", |l| l.states[0].role = StateRole::Device),
        ("ledgers", |l| l.states[0].role = StateRole::Ledger(TypeId(2))),
        ("views", |l| l.types[2].view_of = Some(TypeId(1))),
        ("replicated", |l| l.states[0].level = Some(Level::Eventual)),
        ("given_places", |l| {
            let place = Place { path: vec![PlaceStep::Field { ty: TypeId(2), index: 0 }], ..whole() };
            l.tests[0].given = vec![Given::Place { place, value: *one() }];
        }),
        ("given_joins", |l| {
            l.tests[0].given.push(Given::Join { test: TestId(0), takes: Vec::new(), call: *one() });
        }),
        ("given_calls", |l| l.tests[0].given.push(Given::Do(*one()))),
        ("law_starts", |l| l.laws[0].given.push(Given::Test(TestId(0)))),
        ("value_laws", |l| l.laws[0].trace = None),
        ("planned_faults", |l| l.laws[0].calls_out.push(RuleId(0))),
        ("compared_worlds", |l| (l.laws[0].beside, l.laws[0].fires) = (Some(0), vec![RuleId(0)])),
        ("laws", |l| l.laws[0].crash = true),
        ("laws", |l| l.laws[0].deadlines.push((FlowId(0), 0))),
        ("operations", |l| l.handlers[0].ops[0].open = true),
        ("operations", |l| l.handlers[0].ops[0].native = Some(EngineOp::ALL[0])),
        ("note_values", |l| {
            let args = vec![NoteArg { param: "to".into(), value: NoteValue::Name("client".into()) }];
            l.rules[0].triggers.push(Note { library: "lib".into(), name: "on".into(), args });
        }),
    ];
    assert!(named(&plain()).is_empty(), "{:?}", named(&plain()));
    for (form, change) in changes {
        let mut lir = plain();
        change(&mut lir);
        assert_eq!(named(&lir), [*form]);
    }
}

/// What every printer starts from: a form that is on no list would let `UNPRINTED` out.
#[test]
fn a_program_is_refused_with_every_form_it_holds() {
    let forms: Vec<Form> = FORMS.iter().map(|(_, f)| *f).collect();
    assert!(pending::refuse(&plain(), &forms).is_ok());
    let mut lir = plain();
    lir.fns[0].memo = Some(1);
    lir.fns[0].pre.push(contract());
    let refused = pending::refuse(&lir, &forms).unwrap_err();
    assert_eq!(refused.len(), 2, "{refused:?}");
}

/// A printer writes every operation of a library that a program uses, called or not, and every state of a pretend.
#[test]
fn an_operation_that_nobody_calls_is_refused_by_its_type() {
    let at = |lo| Span { lo, ..one().span };
    let mut lir = plain();
    lir.fns.pop();
    let op = |params, result, lo| HandlerOp {
        name: "later".into(),
        kind: OpKind::Fn,
        params,
        result,
        uses: Vec::new(),
        fails: None,
        open: false,
        native: None,
        span: at(lo),
    };
    lir.handlers[0].ops.push(op(None, LTy::list(LTy::Float), 7));
    lir.handlers[0].ops.push(op(Some(vec![param("t", LTy::Time, DTy::Time)]), LTy::Unit, 8));
    let state = vec![param("sent", LTy::Bytes, DTy::Bytes)];
    let (name, handler) = ("Off".into(), HandlerId(0));
    let (config, records, arms) = (Vec::new(), vec![false; state.len()], Vec::new());
    lir.pretends.push(Pretend { name, span: at(9), handler, config, state, records, arms });
    for (form, place, decl) in
        [(pending::floats as Form, 7, "lib.h.later"), (pending::times, 8, "lib.h.later"), (pending::bytes, 9, "Off")]
    {
        let found = form(&lir);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].span, found[0].decl.as_deref()), (Some(at(place)), Some(decl)));
    }
}
