//! An app as data, on small programs.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

mod support;

use spec_lang_emit::model::{AppModel, Callable, CallableIndex, Shape, StateShape};
use spec_lang_emit::project::location;
use support::{Program, SHELL, directory, program};

fn over_shell(test: &str, modules: &[(&str, &str)]) -> Program {
    program(directory(test, &[("shell/vocab.slg", SHELL)]), modules)
}

fn model(p: &Program) -> AppModel {
    AppModel::of(&p.lir, &p.facts, p.app()).unwrap_or_else(|ds| panic!("{ds:?}"))
}

fn rule<'a>(m: &'a AppModel, name: &str) -> &'a Callable {
    m.rules.iter().find(|r| r.info.name == name).unwrap()
}

/// The program of the bug a written `@uses` hides: no note says `bump` writes, so an app that trusted notes would not
/// store what it wrote.
#[test]
fn a_private_rule_without_uses_writes() {
    let p = over_shell(
        "private_rule",
        &[(
            "tally",
            "state count: Int = 0;
rule bump() = { count = count + 1; }
rule twice() = { bump(); bump(); }
rule show() -> Int = count;
@target(rust)
@bin(\"tally\")
app Tally(rules: [twice, show]);",
        )],
    );
    let m = model(&p);
    let names: Vec<&str> = m.rules.iter().map(|r| r.info.name.as_str()).collect();
    assert_eq!(names, ["bump", "twice", "show"], "every rule it reaches");
    for (name, reads, writes) in [("bump", 1, 1), ("twice", 1, 1), ("show", 1, 0)] {
        let r = rule(&m, name);
        assert!(r.uses.is_empty());
        assert_eq!((r.reads.len(), r.writes.len()), (reads, writes), "{name}");
    }
    assert_eq!(m.params[0].decls, [CallableIndex::Rule(1), CallableIndex::Rule(2)]);
}

#[test]
fn a_type_that_holds_itself_is_in_the_table_once() {
    let p = over_shell(
        "types",
        &[(
            "m",
            "type Size = 1..<5;
type Tree = Leaf | Node(l: Tree, size: Size);
rule put(t: Tree, all: List[Tree] = []) -> (Size, Text) = { return (1, \"a\"); }
app A(rules: [put]);",
        )],
    );
    let m = model(&p);
    let words: Vec<&str> = m.types.iter().map(|t| t.word.as_str()).collect();
    assert_eq!(words, ["tree", "size", "list_tree", "tuple_size_text", "text"]);
    let Shape::Sum { variants, .. } = &m.types[0].shape else { panic!("{:?}", m.types[0]) };
    assert_eq!(variants[1].fields.iter().map(|f| f.ty).collect::<Vec<_>>(), [0, 1]);
    let size = &m.types[1];
    assert_eq!((&size.shape, size.bounds, size.trivial), (&Shape::Int, Some((1, 4)), false));
    assert_eq!((size.shown.as_str(), m.types[2].shown.as_str()), ("Size", "List[Tree]"));
    let put = rule(&m, "put");
    assert_eq!(put.params.iter().map(|p| p.has_default).collect::<Vec<_>>(), [false, true]);
    assert_eq!(put.result, 3);
}

#[test]
fn two_states_of_one_name_are_told_apart() {
    let p = over_shell(
        "states",
        &[
            ("a", "state n: Int = 0;\nstate only: Int = 0;\npub rule up() = { n = n + 1; }"),
            ("b", "use a;\nstate n: Int = 0;\nrule go() = { a.up(); n = 2; }\napp A(rules: [go]);"),
        ],
    );
    let m = model(&p);
    assert_eq!(m.states.iter().map(|s| s.key.as_str()).collect::<Vec<_>>(), ["a.n", "only", "b.n"]);
    assert_eq!(rule(&m, "go").writes.len(), 2);
}

/// What another module keeps is not the app's to store, whatever its name and whether or not it is plain data.
#[test]
fn an_app_stores_the_states_of_the_modules_whose_rules_it_reaches() {
    let p = over_shell(
        "stored",
        &[
            ("a", "state n: Int = 0;\npub rule up() = { n = n + 1; }"),
            ("b", "state version: Int = 0;\nstate first: Int = 0;\npub rule set() = { version = 1; first = 2; }"),
            (
                "c",
                "use b;\nstate last: Int = 0;\npub rule go() = { last = n(); }\nfn n() -> Int = b.first;\napp A(rules: [go]);",
            ),
            ("d", "use a;\nuse b;\npub rule all() = { a.up(); b.set(); }\napp B(rules: [all]);"),
        ],
    );
    let stored = |app: &str| {
        let app = p.lir.apps.iter().find(|a| a.name == app).unwrap();
        let states = AppModel::of(&p.lir, &p.facts, app).unwrap_or_else(|ds| panic!("{ds:?}")).states;
        states.iter().map(|s| format!("{} as {}", p.lir.state(s.id).info.qualified, s.key)).collect::<Vec<_>>()
    };
    assert_eq!(stored("A"), ["c.last as last"], "a state that is only read keeps its initial value");
    assert_eq!(
        stored("B"),
        ["a.n as n", "b.version as b.version", "b.first as first"],
        "`version` is the store's own; `all` has no state in its module"
    );
}

/// One timer, and a listener in a module that no command reaches.
const WAITS: &[(&str, &str)] = &[
    (
        "a",
        "event rang(n: Int);
state kernel: Int = 0;
state at: Time;
@on(every(1h))
pub rule ring() = { at = now(); rang.emit(kernel); }
pub rule set(n: Int) = { kernel = n; }
@bin(\"a\") app A(rules: [ring]);
@bin(\"b\") app B(rules: [set]);
@bin(\"c\") app C(rules: [set, ring]);
rule by_hand() = { ring(); }
@bin(\"d\") app D(rules: [by_hand]);",
    ),
    ("b", "use a;\nstate heard: Int = 0;\n@on(a.rang)\nrule hear(n: Int) = { heard = n; }"),
];

#[test]
fn an_app_in_which_something_waits_keeps_that_too() {
    let p = over_shell("waits", WAITS);
    let m = AppModel::of(&p.lir, &p.facts, &p.lir.apps[0]).unwrap_or_else(|ds| panic!("{ds:?}"));
    let keys = |states: &[StateShape]| states.iter().map(|s| s.key.clone()).collect::<Vec<_>>();
    assert_eq!(
        keys(&m.states),
        ["a.kernel", "at", "heard"],
        "`kernel` is the store's own; a listener's module is stored"
    );
    let waits = m.waits.expect("something waits");
    assert!(waits.falls);
    assert_eq!(keys(&waits.states), ["now", "counters", "queue", "dead", "due_next"]);
    let at = m.states.iter().find(|s| s.key == "at").unwrap();
    assert_eq!(m.types[at.ty].shape, Shape::Time);
}

#[test]
fn an_app_names_every_timer_of_its_program() {
    let p = over_shell("timers", WAITS);
    // `D` reaches it by a call: the clock begins only what the app names.
    for (app, name) in [(&p.lir.apps[1], "B"), (&p.lir.apps[3], "D")] {
        let refused = AppModel::of(&p.lir, &p.facts, app).expect_err("a refusal");
        let said: Vec<_> = refused.iter().map(|d| (d.code, d.decl.as_deref(), d.message.as_str())).collect();
        let why = format!("unsupported: a timer that the app `{name}` does not name: its times would pass unseen");
        assert_eq!(said, [("E-UNSUPPORTED", Some("a.ring"), why.as_str())]);
    }
    assert!(AppModel::of(&p.lir, &p.facts, &p.lir.apps[2]).is_ok());
}

#[test]
fn no_command_is_a_task() {
    let text = "state n: Int = 0;
rule one() = { n = 1; }
@on(cmd(\"work\"))
task work() = { one(); }
@bin(\"a\") app A(rules: [work]);";
    let p = over_shell("task_command", &[("m", text)]);
    let refused = AppModel::of(&p.lir, &p.facts, p.app()).expect_err("a refusal");
    let said: Vec<_> = refused.iter().map(|d| (d.decl.as_deref(), d.message.as_str())).collect();
    assert_eq!(said, [(Some("m.work"), "unsupported: a task that a command calls: let a rule start it")]);

    let started = text
        .replace("@bin(\"a\") app A(rules: [work]);", "rule go() = { work.start(); }\n@bin(\"a\") app A(rules: [go]);");
    let p = over_shell("task_started", &[("m", &started)]);
    assert!(AppModel::of(&p.lir, &p.facts, p.app()).is_ok(), "no command calls one that the app does not name");
}

/// A handler whose replies come from outside.
const FAR: &str = "@uses(far.call)
handler far {
  @uses(far.call)
  @fails(Lost)
  task ask(n: Int) -> Int;
}
";

/// An app whose task asks `far`, and then does `step`, which fails with one of `errors`.
fn over_far(test: &str, before: &str, step: &str, errors: &str) -> Result<AppModel, Vec<String>> {
    let libs = directory(test, &[("shell/vocab.slg", SHELL), ("far/vocab.slg", FAR)]);
    let text = format!(
        "use far;\nstate n: Int = 0;\n{before}
rule add(by: Int) = {{ n = n + by; }}
@fails(Lost{errors})\ntask work() = {{\n  let got = far.ask(1);\n  {step}\n  add(got);\n}}
rule go() = {{ work.start(); }}\n@bin(\"a\") app A(rules: [go]);"
    );
    let p = program(libs, &[("m", &text)]);
    AppModel::of(&p.lir, &p.facts, p.app()).map_err(|ds| ds.into_iter().map(|d| d.message).collect())
}

#[test]
fn a_task_that_asks_the_outside_has_its_journal_in_the_store() {
    let late = "type Late(by: Int);\n@fails(Late)\nrule late(by: Int) = { fail Late(by); }";
    let waits = over_far("journal", late, "late(2);", ", Late").unwrap().waits.expect("a run waits");
    assert_eq!(
        waits.asks.iter().map(|a| (a.name.as_str(), a.fails.as_deref())).collect::<Vec<_>>(),
        [("far.ask", Some("Lost"))]
    );
    let sites: Vec<_> = waits.journal.sites.iter().flatten().map(|s| s.name.as_str()).collect();
    assert_eq!(sites, ["m.work#0", "m.work#1", "m.work#2"]);
    let errors: Vec<_> = waits.journal.errors.iter().map(|e| (e.name.as_str(), e.is_named, e.fields.len())).collect();
    assert_eq!(errors, [("Late", true, 1)]);
}

#[test]
fn what_no_rule_of_the_app_comes_to_is_no_call_of_it() {
    let libs = directory("unreached", &[("shell/vocab.slg", SHELL), ("far/vocab.slg", FAR)]);
    let text = "use far;\nstate n: Int = 0;\n@fails(Lost)\ntask work() = { let got = far.ask(1); add(got); }
task calm() = { add(2); }
rule add(by: Int) = { n = n + by; }\nrule go() = { work.start(); }\nrule stay() = { calm.start(); }
@bin(\"a\") app A(rules: [go]);\n@bin(\"b\") app B(rules: [stay]);";
    let p = program(libs, &[("m", text)]);
    let asks = |i: usize| {
        let waits = AppModel::of(&p.lir, &p.facts, &p.lir.apps[i]).unwrap().waits.expect("a run waits");
        (waits.asks.len(), waits.journal.sites.iter().flatten().count())
    };
    assert_eq!([asks(0), asks(1)], [(1, 2), (0, 0)]);
}

#[test]
fn a_journal_keeps_what_has_one_form_only() {
    let refused = |test: &str, before: &str, step: &str, errors: &str| {
        over_far(test, before, step, errors).expect_err("a refusal")
    };
    let two = "@fails(Late)\nrule one() = { fail Late(1); }\n@fails(Late)\nrule two() = { fail Late(\"a\"); }";
    let elsewhere = "unsupported: the error `Late` in an app whose tasks call the outside: it has other data elsewhere, so declare it";
    assert_eq!(refused("two_errors", two, "one();\n  two();", ", Late"), [elsewhere]);
    let raw = "rule raw() -> Bytes = { return b\"a\"; }";
    let value = "unsupported: a step whose value is not plain data, in a task of an app that calls the outside";
    assert_eq!(refused("no_data", raw, "let _ = raw();", ""), [value]);
}

#[test]
fn no_task_of_an_app_waits_for_the_run_of_another() {
    let text = "state n: Int = 0;
rule one() -> Int = { n = n + 1; return n; }
@idempotent(key)
task paid(key: Text) -> Int = { return one(); }
task ship(key: Text) = { paid(key); }
rule ask(key: Text) = { ship.start(key); }
@bin(\"a\") app A(rules: [ask]);";
    let p = over_shell("task_waits", &[("m", text)]);
    let refused = AppModel::of(&p.lir, &p.facts, p.app()).expect_err("a refusal");
    let said: Vec<_> = refused.iter().map(|d| (d.decl.as_deref(), d.message.as_str())).collect();
    let why = "unsupported: a task that waits for the run of another: a store has no form for it";
    assert_eq!(said, [(Some("m.ship"), why)]);
}

#[test]
fn a_reply_that_is_kept_is_kept_between_two_runs() {
    let kept = "state n: Int = 0;
@idempotent(key)
rule pay(key: Text) = { n = n + 1; }
@bin(\"a\") app A(rules: [pay]);";
    let waits = model(&over_shell("kept_reply", &[("m", kept)])).waits.expect("a reply is kept");
    assert_eq!((waits.falls, waits.states.len()), (false, 1));
}

#[test]
fn a_fn_over_a_foreign_type_can_name_an_asset() {
    let p = program(
        directory("asset", &[("shell/vocab.slg", SHELL)]),
        &[(
            "m",
            "type Tune = Hop | Fall;
type Other = X | Y;
@uses(say.write)
rule play(t: Tune) = foreign c \"noise#Play\";
fn file(t: Tune) -> Text = match t { Hop => \"hop\"; Fall => \"fall\"; }
fn other(t: Other) -> Int = 1;
rule go() = { play(Hop); }
app A(rules: [go]);",
        )],
    );
    let m = model(&p);
    assert_eq!(m.fns.iter().map(|f| f.info.name.as_str()).collect::<Vec<_>>(), ["file"]);
    assert_eq!((m.externs.len(), m.externs[0].body.symbol.as_str()), (1, "Play"));
    assert!(rule(&m, "play").foreign.is_some() && rule(&m, "go").foreign.is_none());
    assert!(!m.fns[0].needs_machine);
}

#[test]
fn a_rule_an_app_calls_takes_plain_data_only() {
    let p = over_shell(
        "not_data",
        &[
            (
                "gate",
                "state open: Bool = false;\npub rule lift() = { open = true; }\npub rule drop() = { open = false; }",
            ),
            (
                "m",
                "use gate;
type Change = gate.lift | gate.drop;
rule replay(c: Change) = { gate.lift(); }
app A(rules: [replay]);",
            ),
        ],
    );
    let errors = AppModel::of(&p.lir, &p.facts, p.app()).unwrap_err();
    assert_eq!((errors.len(), errors[0].code), (1, "E-UNSUPPORTED"));
    assert_eq!(errors[0].span.map(|s| location(&p.lir, s)), Some("m.slg:4".into()));
}

/// An error is told by its bare name, so an app answers with one of each name: of those that it can raise.
#[test]
fn only_errors_that_the_app_raises_are_told_apart() {
    let of = |test: &str, rules: &str| {
        let raises = |word: &str| {
            format!(
                "use errors;
error NotPaid(no: Int) = \"{word} {{no}}\";
@why(\"x\")
pub rule {word}(no: Int) = {{ if no > 1 {{ fail NotPaid(no: no); }} }}"
            )
        };
        let app = format!(
            "use a;\nuse b;
rule posts_then_ships(no: Int) = {{ if try_call(b.post(no)).is(Ok(_)) {{ a.ship(no); }} }}
rule posts_or_ships(no: Int) = {{ match try_call(b.post(no)) {{ Ok(_) => {{}} Err(_) => {{ a.ship(no); }} }} }}
app A(rules: [{rules}]);"
        );
        let libs = directory(test, &[("shell/vocab.slg", SHELL)]);
        ["errors", "vocab"].iter().for_each(|name| support::copy(&support::libs().join(name), &libs.join(name)));
        let p = program(libs, &[("a", &raises("ship")), ("b", &raises("post")), ("m", &app)]);
        let model = AppModel::of(&p.lir, &p.facts, p.app());
        model.map(|m| m.sentences.len()).map_err(|ds| ds[0].message.clone())
    };
    assert_eq!(of("raises_one", "a.ship"), Ok(1));
    // The other is handled on the way: nobody outside is told of it.
    assert_eq!(of("handles_one", "posts_then_ships"), Ok(1));
    assert_eq!(of("catches_one", "posts_or_ships"), Ok(1));
    let both = of("raises_both", "a.ship, b.post").unwrap_err();
    assert!(both.contains("an error with the name of `b.NotPaid`, in an app that answers with both"), "{both}");
}

#[test]
fn a_location_is_the_same_wherever_the_build_ran() {
    let p = over_shell("location", &[("todo.board", "\nrule go() = { say.line(\"a\"); }\napp A(rules: [go]);")]);
    let go = &p.lir.rules.iter().find(|r| r.info.name == "go").unwrap().info;
    assert_eq!(location(&p.lir, go.span), "todo/board.slg:3");
}
