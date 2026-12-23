//! What `expand` makes of forms that `vectors/world` has in one shape only, and what it refuses (`README.md`, The world,
//! In the LIR). The programs are source; the flows are put into the LIR by hand.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_ir::{FnId, Over, RuleId, Subject, TypeId};
use spec_lang_lir::eval::{CheckOutcome, Config, run_all};
use spec_lang_lir::node::{Expr, ExprKind, Via};
use spec_lang_lir::print::text;
use spec_lang_lir::{Edge, Flow, Guard, GuardKind, Info, LTy, Lir, Refusal, StateRole, Within, expand, vectors};
use spec_lang_syntax::Span;
use spec_lang_types::Checked;
use spec_lang_wire::Json;

fn lowered(src: &str) -> Lir {
    let p = spec_lang_ir::load_sources(vec![("m".into(), "m.slg".into(), src.to_string())]);
    let p = p.unwrap_or_else(|f| panic!("{}", f.render()));
    spec_lang_lir::lower(&Checked::typed(p).unwrap()).unwrap_or_else(|ds| panic!("{ds:?}"))
}

const NOWHERE: Span = Span { file: spec_lang_syntax::FileId(0), lo: 0, hi: 0 };

/// `Life`, over `Row.status`, with an edge for each `(from, to, by which rule)`; without a rule, after `d`.
fn flow(lir: &mut Lir, edges: &[(u32, u32, &str)], deadlines: &[(u32, u32, i128)]) {
    let record = lir.types.iter().position(|t| t.info.name == "Row").unwrap();
    let rule = |name: &str| RuleId(u32::try_from(lir.rules.iter().position(|r| r.info.name == name).unwrap()).unwrap());
    let edge = |from, to, via, after| Edge { from, to, via, by: None, after, span: NOWHERE };
    let by_rule = edges.iter().map(|(a, b, r)| edge(*a, *b, Some(rule(r)), None));
    let edges = by_rule.chain(deadlines.iter().map(|(a, b, d)| edge(*a, *b, None, Some(*d)))).collect();
    let info = Info { name: "Life".into(), qualified: "m.Life".into(), ..lir.types[record].info.clone() };
    lir.flows.push(Flow { info, record: TypeId(u32::try_from(record).unwrap()), field: 0, edges });
}

/// What each test of the program ends with: nothing, or its code and what it says.
fn failures(lir: &Lir) -> Vec<String> {
    let said = |c: CheckOutcome| c.diag.map(|d| format!("{}: {} {}", c.name, d.code, d.message));
    run_all(lir, Config::default()).into_iter().filter_map(said).collect()
}

const ROWS: &str = "
type Status = A | B | C;
type Row(status: Status, n: Int);
type Box(row: Row, spare: Option[Row]);
";

/// A record under a field, under `Some`, and as a whole state: what is a move, what only appears, and what goes.
#[test]
fn a_flow_guards_every_place_its_record_can_stand_in() {
    let mut lir = lowered(&format!(
        "{ROWS}
state one: Row = Row(A, n: 0);
state boxes: Map[Int, Box];

rule add(k: Int, more: Option[Row]) = {{ boxes[k] = Box(Row(A, n: 1), spare: more); }}
rule field(k: Int) = {{ boxes[k].row.status = B; }}
rule outer(k: Int) = {{ field(k); }}
rule record(k: Int, to: Status) = {{ boxes[k].row = Row(to, n: 2); }}
rule count(k: Int) = {{ boxes[k].row.n = 9; }}
rule fill(k: Int, to: Status) = {{ boxes[k].spare = Some(Row(to, n: 3)); }}
rule none_left(k: Int) = {{ boxes[k].spare = none; }}
rule clear() = {{ boxes = Map(); }}
rule all() = {{ boxes = Map(1 -> Box(Row(B, n: 4), spare: none), 2 -> Box(Row(C, n: 5), spare: none)); }}
rule state_field() = {{ one.status = B; }}
rule state_whole() = {{ one = Row(C, n: 6); }}

test a_field = {{
  add(1, more: none);
  outer(1);
  boxes[1].row -> Row(B, n: 1);
  outer(1) -> fail IllegalMove;
  field(2) -> fail Missing;
}}

test the_record = {{
  add(1, more: none);
  record(1, to: A);
  record(1, to: C) -> fail IllegalMove;
  record(1, to: B);
  count(1);
  boxes[1].row -> Row(B, n: 9);
}}

test what_appears_and_goes = {{
  add(1, more: Some(Row(C, n: 0)));
  none_left(1);
  fill(1, to: A);
  fill(1, to: C) -> fail IllegalMove;
  fill(1, to: B);
  clear();
  add(1, more: Some(Row(A, n: 0)));
  boxes[1].spare -> Some(Row(A, n: 0));
}}

test the_whole_state = {{
  add(1, more: none);
  add(3, more: Some(Row(A, n: 0)));
  all();
  boxes.size -> 2;
  add(1, more: none) -> fail IllegalMove;
}}

test a_state_that_is_the_record = {{
  state_whole() -> fail IllegalMove;
  state_field();
  one -> Row(B, n: 0);
  state_whole();
  one -> Row(C, n: 6);
}}
"
    ));
    // A -> A: a write of the field itself is a move also to where it stands; around it, only a difference is one.
    let edges = [(0, 1, "field"), (0, 1, "record"), (0, 1, "fill"), (0, 1, "all"), (0, 1, "state_field")];
    flow(&mut lir, &[&edges[..], &[(1, 2, "state_whole")]].concat(), &[]);
    expand(&mut lir, Vec::new()).unwrap();
    assert_eq!(failures(&lir), [""; 0]);
    assert!(lir.kernel.is_none(), "nothing here waits");
}

#[test]
fn a_deadline_is_named_by_the_way_to_its_place() {
    let names = |src: &str| {
        let mut lir = lowered(&format!("{ROWS}{src}"));
        flow(&mut lir, &[], &[(0, 1, 5)]);
        expand(&mut lir, Vec::new()).unwrap();
        let rules = &lir.kernel.as_ref().unwrap().falls;
        assert!(!rules.is_empty());
        lir.rules.iter().filter(|r| r.info.name.starts_with("Life")).map(|r| r.info.name.clone()).collect::<Vec<_>>()
    };
    assert_eq!(names("state rows: Map[Int, Row];"), ["Life"]);
    assert_eq!(names("state one: Row = Row(A, n: 0);\nstate rows: Map[Int, Row];"), ["Life_one", "Life_rows"]);
    let nested = "type Pair(left: Row, right: Row);\nstate pairs: Map[Int, Pair];";
    assert_eq!(names(nested), ["Life_pairs_left", "Life_pairs_right"]);
}

/// Each with a word of what is said.
#[test]
fn what_no_side_has_a_meaning_for_is_refused() {
    let refused = |src: &str, deadlines: &[(u32, u32, i128)], word: &str| {
        let mut lir = lowered(&format!("{ROWS}{src}"));
        flow(&mut lir, &[], deadlines);
        let ds = expand(&mut lir, Vec::new()).unwrap_err();
        assert!(ds.iter().all(|d| d.code == "E-UNSUPPORTED"), "{ds:?}");
        assert!(ds.iter().any(|d| d.message.contains(word)), "{ds:?}");
    };
    refused("state rows: List[Row];", &[], "List");
    refused("state rows: Set[Row];", &[], "Set");
    refused("state rows: Map[Row, Int];", &[], "key");
    refused("type Tree(row: Row, more: Map[Int, Tree]);\nstate trees: Map[Int, Tree];", &[], "holds itself");
    refused("state boxes: Map[Int, Box];", &[(0, 1, 5)], "Some");
}

/// A program of `vectors/world`, its text changed first.
fn world(name: &str, change: impl Fn(String) -> String) -> Json {
    let path = format!("{}/vectors/world/{name}.json", env!("CARGO_MANIFEST_DIR"));
    Json::parse(&change(std::fs::read_to_string(path).unwrap())).unwrap()
}

#[test]
fn a_task_that_stops_has_no_result_and_its_budget_is_per_attempt() {
    let budget = |task: &str, per, over| {
        let (mut lir, ticks) = vectors::unexpanded(&world("tasks", |s| s)).unwrap();
        let task = lir.rules.iter_mut().find(|r| r.info.name == task).unwrap();
        task.budget.within = Some(Within { limit: 5, per, over });
        expand(&mut lir, ticks).map_err(|ds| ds.iter().map(|d| (d.code, d.message.clone())).collect::<Vec<_>>())
    };
    assert!(budget("goes_on", None, Over::Stop).is_ok());
    // Three tasks call `walk`. With a budget that ends it, it has a run of its own, and they are refused too.
    for (task, per, over, why, callers) in
        [("walk", None, Over::Stop, "a task with a result", 3), ("goes_on", Some(10), Over::Refuse, "per: ..", 0)]
    {
        let refused = budget(task, per, over).unwrap_err();
        assert!(refused.iter().all(|(code, _)| *code == "E-UNSUPPORTED"), "{refused:?}");
        let (calls, own): (Vec<_>, Vec<_>) = refused.iter().partition(|(_, why)| why.contains("a run of its own"));
        assert_eq!((calls.len(), own.len()), (callers, 1), "{task}: {refused:?}");
        assert!(own[0].1.contains(why), "{refused:?}");
    }
}

#[test]
fn a_rule_left_behind_is_told_all_it_asks_for() {
    let told = |forget: bool| {
        let (mut lir, ticks) = vectors::unexpanded(&world("retry", |s| s)).unwrap();
        let retries = lir.rules.iter_mut().filter_map(|r| r.task.as_mut()).flat_map(|t| &mut t.retry);
        let args = retries.filter_map(|r| r.exhausted.as_mut()).flat_map(|x| &mut x.args);
        args.for_each(|a| *a = a.filter(|_| !forget));
        expand(&mut lir, ticks).map_err(|ds| ds.into_iter().map(|d| d.message).collect::<Vec<_>>())
    };
    assert!(told(false).is_ok());
    let refused = told(true).unwrap_err();
    assert!(refused.iter().all(|d| d.contains("takes its default")), "{refused:?}");
}

/// No program of `vectors/world` says `over: report`.
#[test]
fn a_task_over_its_budget_that_only_reports_goes_on() {
    let traces = |change: &dyn Fn(String) -> String| {
        let lir = vectors::world(&world("budget", change)).unwrap();
        let all = run_all(&lir, Config { digests: true, traces: 1, ..Config::default() });
        all.into_iter().map(|c| c.digest.map(|d| format!("{d:?}"))).collect::<Vec<_>>()
    };
    let without = traces(&|s| s.replace("\"within\"", "\"no\""));
    assert_eq!(traces(&|s| s.replace("\"stop\"", "\"report\"").replace("\"refuse\"", "\"report\"")), without);
    assert_ne!(traces(&|s| s), without);
}

#[test]
fn a_program_may_have_a_module_named_kernel() {
    let named = |s: String| s.replace("\"name\": \"clock\"", "\"name\": \"kernel\"");
    let lir = vectors::world(&world("clock", named)).unwrap();
    let modules: Vec<&str> = lir.modules.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(modules[1..], ["kernel", "kernel_"]);
    assert_eq!(lir.state(lir.kernel.as_ref().unwrap().now).info.qualified, "kernel_.now");
}

/// One question before the body is about one write, straight to the field.
#[test]
fn a_guard_of_an_edge_is_asked_for_each_write_or_refused() {
    let refused = |body: &str, guarded: bool| {
        let mut lir = lowered(&format!("{ROWS}state one: Row = Row(A, n: 0);\nrule go() = {{ {body} }}"));
        flow(&mut lir, &[(0, 1, "go"), (1, 2, "go")], &[]);
        lir.flows[0].edges[0].by = Some(Subject { f: FnId(0), takes_row: false });
        let rule = lir.rules.iter_mut().find(|r| r.info.name == "go").unwrap();
        let cond = Expr::new(ExprKind::Bool(true), LTy::Bool, NOWHERE);
        let error = Refusal { name: "Forbidden".into(), ty: None, args: Vec::new() };
        let guard = Guard { cond, error, kind: GuardKind::Edge, span: NOWHERE, via: Via::default() };
        rule.guards.extend(guarded.then_some(guard));
        expand(&mut lir, Vec::new()).err().map(|ds| {
            assert_eq!((ds.len(), ds[0].code), (1, "E-UNSUPPORTED"), "{body}");
            assert!(ds[0].message.contains("`by`"), "{}", ds[0].message);
        })
    };
    assert_eq!(refused("one.n = 1; one.status = B;", true), None);
    for (body, guarded) in [
        ("one.status = B;", false),
        ("one.status = B; one.status = C;", true),
        ("for i in 0..<2 { one.status = B; }", true),
        ("one = Row(B, n: 1);", true),
    ] {
        assert_eq!(refused(body, guarded), Some(()), "{body}");
    }
}

#[test]
fn a_program_with_none_of_the_forms_is_left_as_it_is() {
    let mut lir = lowered("state n: Int = 0;\nrule add(k: Int) = { n = n + k; }\ntest t = { add(2); n -> 2; }");
    let before = text::program(&lir);
    expand(&mut lir, Vec::new()).unwrap();
    assert_eq!(text::program(&lir), before);
}

/// Every state that `expand` adds is hidden from the program, and no name is given twice.
#[test]
fn what_is_added_has_names_of_its_own() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/vectors/world");
    let mut kernels = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let json = Json::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let (mut lir, ticks) = vectors::unexpanded(&json).unwrap();
        let states = lir.states.len();
        expand(&mut lir, ticks).unwrap();
        kernels += usize::from(lir.kernel.is_some());
        assert!(lir.states[states..].iter().all(|s| s.role == StateRole::Kernel), "{path:?}");
        assert_eq!(given_twice(&lir), [""; 0], "{path:?}");
    }
    assert!(kernels > 8);

    // Two names of the program that are one word in the kernel's module.
    let mut lir = lowered(&format!("{ROWS}state rows: Map[Int, Row];"));
    flow(&mut lir, &[], &[(0, 1, 5)]);
    flow(&mut lir, &[], &[(1, 2, 5)]);
    lir.flows[1].info.name = "life".into();
    lir.flows[1].info.qualified = "m.life".into();
    expand(&mut lir, Vec::new()).unwrap();
    assert_eq!(given_twice(&lir), [""; 0]);
}

fn given_twice(lir: &Lir) -> Vec<&str> {
    let infos = lir.types.iter().map(|t| &t.info).chain(lir.states.iter().map(|s| &s.info));
    let infos = infos.chain(lir.fns.iter().map(|f| &f.info)).chain(lir.rules.iter().map(|r| &r.info));
    let mut names: Vec<&str> = infos.map(|i| i.qualified.as_str()).collect();
    names.sort_unstable();
    names.windows(2).filter(|w| w[0] == w[1]).map(|w| w[0]).collect()
}
