//! What `expand` makes of forms that `vectors/world` has in one shape only, and what it refuses (`README.md`, The world,
//! In the LIR). The programs are source; the flows are put into the LIR by hand.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_ir::{FnId, Over, RuleId, StateId, Subject, TypeId};
use spec_lang_lir::eval::{CheckOutcome, Config, run_all};
use spec_lang_lir::node::PlaceStep;
use spec_lang_lir::print::text;
use spec_lang_lir::program::{Asked, TaskRuns, TypeDef};
use spec_lang_lir::{Edge, Flow, Info, Lir, StateRole, Within, expand, vectors};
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
    lir.flows.push(Flow { info, records: vec![TypeId(u32::try_from(record).unwrap())], field: 0, edges });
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
    expand(&mut lir, Vec::new(), false).unwrap();
    assert_eq!(failures(&lir), [""; 0]);
    assert!(lir.kernel.is_none(), "nothing here waits");
}

#[test]
fn a_deadline_is_named_by_the_way_to_its_place() {
    let names = |src: &str| {
        let mut lir = lowered(&format!("{ROWS}{src}"));
        flow(&mut lir, &[], &[(0, 1, 5)]);
        expand(&mut lir, Vec::new(), false).unwrap();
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
        let ds = expand(&mut lir, Vec::new(), false).unwrap_err();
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
fn a_task_that_stops_has_no_result() {
    let budget = |task: &str, over| {
        let (mut lir, ticks) = vectors::unexpanded(&world("tasks", |s| s)).unwrap();
        let task = lir.rules.iter_mut().find(|r| r.info.name == task).unwrap();
        task.budget.within = Some(Within { limit: 5, per: None, over });
        expand(&mut lir, ticks, false).map_err(|ds| ds.iter().map(|d| (d.code, d.message.clone())).collect::<Vec<_>>())
    };
    assert!(budget("goes_on", Over::Stop).is_ok());
    let refused = budget("walk", Over::Stop).unwrap_err();
    assert!(matches!(&refused[..], [("E-UNSUPPORTED", said)] if said.contains("a task with a result")), "{refused:?}");
}

/// Who waits for a run, and for whose, is made for the tasks that it can happen to, and for no other program.
#[test]
fn only_a_task_that_calls_one_with_a_run_can_wait_for_it() {
    let made = |folder: &str, name: &str| {
        let path = format!("{}/vectors/{folder}/{name}.json", env!("CARGO_MANIFEST_DIR"));
        let lir = vectors::world(&Json::parse(&std::fs::read_to_string(path).unwrap()).unwrap()).unwrap();
        let kernel = lir.kernel.as_ref().unwrap();
        let of = |is: &dyn Fn(&TaskRuns) -> bool| {
            let runs = kernel.runs.iter().filter(|t| is(t));
            runs.map(|t| lir.rule(t.task).info.name.clone()).collect::<Vec<_>>().join(" ")
        };
        let TypeDef::Sum { variants } = &lir.ty(kernel.entry).def else { panic!("a journal is a sum") };
        let waits = variants.iter().any(|v| v.name == "Waits");
        (of(&|t| t.called.is_some()), of(&|t| t.hold.is_some()), waits)
    };
    assert_eq!(made("world", "tasks"), (String::new(), String::new(), false));
    let called = "keyed twice brief there back".to_string();
    // `through` waits in the steps of `one_call`, which are its own.
    let waiting = "one_call caught through asks_twice no_key both mixed raced either again brief patient there back";
    assert_eq!(made("ahead", "called"), (called, waiting.to_string(), true));
}

/// Two tasks that leave one rule behind, and one of them gives it less: each has a turn of its own in the queue.
#[test]
fn a_rule_left_behind_takes_defaults_for_what_it_is_not_told() {
    let lir = lowered(
        "state given_up: List[Text];
rule bad() = { fail No; }
rule give_up(n: Int, why: Text = \"tired\") = { given_up.push(\"{n} {why}\"); }
@retry(2, exhausted: give_up)
task go(n: Int) = { bad(); }
@retry(2, exhausted: give_up)
task say(why: Text, n: Int) = { bad(); }
test both = {
  go.start(1);
  say.start(\"late\", n: 2);
  tasks.drain();
  assert given_up.size == 2 and \"1 tired\" in given_up and \"2 late\" in given_up;
}",
    );
    let waits = &lir.kernel.as_ref().unwrap().waits;
    assert_eq!(waits.iter().map(|w| &w.given[..]).collect::<Vec<_>>(), [[true, false], [true, true]]);
    assert_eq!(failures(&lir), Vec::<String>::new());
}

/// What a journal calls a site by stays when another task changes.
#[test]
fn a_site_goes_by_its_task_and_its_number_there() {
    let sites = |more: &str| {
        let src = format!(
            "state log: List[Int];
rule note(n: Int) = {{ log.push(n); }}
task first() = {{ note(1);{more} }}
@guard(log.size < 9 else Full)
task second() = {{ note(2); all(note(3), note(4)); }}"
        );
        let lir = lowered(&src);
        let of = |(r, n): &(RuleId, u32)| (lir.rule(*r).info.name.clone(), *n);
        lir.kernel.as_ref().unwrap().sites.iter().map(of).collect::<Vec<_>>()
    };
    let second = |all: Vec<(String, u32)>| all.into_iter().filter(|(task, _)| task == "second").collect::<Vec<_>>();
    let (few, more) = (sites(""), sites(" note(7);"));
    assert_eq!((few.len(), more.len()), (6, 7));
    // The guard, a step, the block, and its two steps.
    assert_eq!(second(few.clone()), (0..5).map(|n| ("second".to_string(), n)).collect::<Vec<_>>());
    assert_eq!(second(few), second(more));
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

/// One question before the body is about one write, straight to the field: each other is asked where it is made.
#[test]
fn a_move_that_the_guard_does_not_speak_for_is_asked_at_its_write() {
    let asks = |body: &str, guarded: bool, by: bool| {
        let by = if by { "by: Int" } else { "" };
        let rules = format!(
            "fn may(by: Int) -> Bool = by == 1;\nrule set() = {{ one.status = A; }}\nrule go({by}) = {{ {body} }}"
        );
        let mut lir = lowered(&format!("{ROWS}state one: Row = Row(A, n: 0);\n{rules}"));
        flow(&mut lir, &[(0, 1, "go"), (1, 2, "go"), (1, 0, "set")], &[]);
        let may = lir.fns.iter().position(|f| f.info.name == "may").unwrap();
        lir.flows[0].edges[0].by = Some(Subject { f: FnId(u32::try_from(may).unwrap()), takes_row: false });
        let field = PlaceStep::Field { ty: lir.flows[0].records[0], index: lir.flows[0].field };
        let asked = Asked { state: StateId(0), path: vec![field], from: vec![0] };
        lir.rules.iter_mut().find(|r| r.info.name == "go").unwrap().asked.extend(guarded.then_some(asked));
        let ends = expand(&mut lir, Vec::new(), false);
        ends.map(|()| lir.fns.iter().any(|f| f.info.name.ends_with("_forbids"))).map_err(|ds| {
            assert!(ds.len() == 1 && ds[0].code == "E-UNSUPPORTED" && ds[0].message.contains("`by`"), "{ds:?}");
        })
    };
    assert_eq!(asks("one.n = 1; one.status = B;", true, false), Ok(false));
    for (body, guarded) in [
        ("one.status = B;", false),
        ("one.status = B; one.status = C;", true),
        ("for i in 0..<2 { one.status = B; }", true),
        ("one = Row(B, n: 1);", true),
        ("set(); one.status = B;", true),
    ] {
        assert_eq!(asks(body, guarded, true), Ok(true), "{body}");
        assert_eq!(asks(body, guarded, false), Err(()), "{body}");
    }
}

#[test]
fn a_program_with_none_of_the_forms_is_left_as_it_is() {
    let mut lir = lowered("state n: Int = 0;\nrule add(k: Int) = { n = n + k; }\ntest t = { add(2); n -> 2; }");
    let before = text::program(&lir);
    expand(&mut lir, Vec::new(), false).unwrap();
    assert_eq!(text::program(&lir), before);
}

/// A store has when a timer is due by its name: its rule, and its trigger by what the arguments are worth. So each has one of
/// its own, also where a rule has the same trigger twice.
#[test]
fn a_timer_has_a_name_of_its_own() {
    let lir = lowered(
        "const beat: Time = 90min;\nstate rung: Int = 0;\n\
         @on(every(beat))\n@on(every(5400s))\n@on(every(2h))\nrule ring() = { rung = rung + 1; }\n\
         @on(every(2h))\nrule other() = { rung = rung + 2; }",
    );
    let names: Vec<&str> = lir.kernel.as_ref().unwrap().timers.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["m.ring every(90min)", "m.ring every(90min) 2", "m.ring every(2h)", "m.other every(2h)"]);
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
        expand(&mut lir, ticks, false).unwrap();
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
    expand(&mut lir, Vec::new(), false).unwrap();
    assert_eq!(given_twice(&lir), [""; 0]);
}

fn given_twice(lir: &Lir) -> Vec<&str> {
    let infos = lir.types.iter().map(|t| &t.info).chain(lir.states.iter().map(|s| &s.info));
    let infos = infos.chain(lir.fns.iter().map(|f| &f.info)).chain(lir.rules.iter().map(|r| &r.info));
    let mut names: Vec<&str> = infos.map(|i| i.qualified.as_str()).collect();
    names.sort_unstable();
    names.windows(2).filter(|w| w[0] == w[1]).map(|w| w[0]).collect()
}
