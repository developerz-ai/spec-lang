//! What the form of a law decides, row by row.

#![allow(clippy::unwrap_used, clippy::panic)]

use spec_lang_ir::laws::{binds_stored, narrowing, start_rules, whole_decides, writers, writers_of_each};
use spec_lang_ir::*;

fn program(modules: &[(&str, &str)]) -> Program {
    let texts = modules.iter().map(|(m, text)| (m.to_string(), format!("{m}.slg"), text.to_string()));
    load_sources(texts.collect()).unwrap_or_else(|e| panic!("{}", e.render()))
}

fn law(p: &Program, name: &str) -> LawId {
    match p.find_decl(name) {
        Ok(DeclRef::Law(l)) => l,
        other => panic!("{name}: {other:?}"),
    }
}

fn names(p: &Program, laws: Vec<LawId>) -> Vec<String> {
    laws.into_iter().map(|l| p.qualified(&p.law(l).info)).collect()
}

const COUNTER: &str = "
state n: Int = 0;
state on: Bool = false;
rule up(k: Int) = { n = n + k; }
rule flip() = { on = not on; }
fn small(t: Trace[up]) -> Bool = t.states.all(it.n < 9);
";

#[test]
fn a_whole_trace_decides_only_where_each_step_and_state_is_asked_by_itself() {
    let rows = [
        ("t.steps.all(it.after.n > 0)", true),
        ("t.states.all(w => w.n > 0)", true),
        ("t.steps.all(s => s.after.n > 0) and t.states.all(w => w.n > 0)", true),
        ("(t.steps.all(s => s.after.n > 0) and t.states.all(it.on)) and t.steps.all(it.before.on)", true),
        ("t.steps.all(s => s.after == s.before or s.event.k > x)", true),
        // Another word than `all`, another operator than `and`.
        ("t.steps.any(it.after.n > 0)", false),
        ("t.steps.all(it.after.on) or t.states.all(it.on)", false),
        ("t.steps.all(it.after.on) implies t.states.all(it.on)", false),
        ("not t.steps.all(it.after.on)", false),
        ("t.steps.all(it.after.on) and t.steps.size < 40", false),
        ("t.steps.all(it.after.on) and true", false),
        ("t.steps.map(it.after).all(it.on)", false),
        // What is asked looks at the trace again.
        ("t.steps.all(s => t.steps.size < 40)", false),
        ("t.states.all(w => w.n <= t.states.last.n)", false),
        ("t.states.all(w => t.steps.all(s => s.after.n >= w.n))", false),
        // Not in sight.
        ("small(t)", false),
        ("t.states.last.n > 0", false),
        ("x > 0", false),
    ];
    for (body, want) in rows {
        let p = program(&[("m", &format!("{COUNTER} law l(t: Trace[up], x: Int) = {body};"))]);
        assert_eq!(whole_decides(&p, law(&p, "m.l")), want, "{body}");
    }
}

/// Whether `narrows`, a law with this trace and body, keeps the traces of another law over `up` from starting.
fn narrows(trace: &str, body: &str) -> bool {
    let text = format!(
        "{COUNTER} law narrows(t: Trace[{trace}]) = {body}; law other(t: Trace[up]) = t.steps.all(it.after.n != 3);"
    );
    let p = program(&[("m", &text)]);
    let found = names(&p, narrowing(&p, law(&p, "m.other")));
    // A law about steps is never assumed, of its own traces neither.
    assert!(!found.contains(&"m.other".to_string()));
    found == ["m.narrows"]
}

#[test]
fn a_law_narrows_when_it_is_over_single_states_and_traces_every_rule_that_writes_what_it_reads() {
    let rows = [
        ("up", "t.states.all(it.n >= 0)", true),
        ("up | flip", "t.states.all(it.n >= 0)", true),
        ("up | flip", "t.states.all(it.n >= 0 or it.on)", true),
        ("up | flip", "t.states.all(it.n >= 0) and t.states.all(w => w.on)", true),
        // `flip` writes `on`.
        ("up", "t.states.all(it.n >= 0 or it.on)", false),
        ("up", "t.states.all(it.n >= 0) and t.states.all(it.on)", false),
        // A world used whole is one of which every state is read.
        ("up", "t.states.all(w => w == w)", false),
        ("up | flip", "t.states.all(w => w == w)", true),
        ("up", "t.states.all(w => \"{w}\" != \"\")", false),
        ("up", "t.states.all(w => [w.n].all(it >= 0))", true),
        // Another form says nothing of where a trace starts.
        ("up", "t.steps.all(it.before.n >= 0)", false),
        ("up", "t.states.all(it.n >= 0) and t.steps.all(it.after.n >= 0)", false),
        ("up", "t.states.last.n >= 0", false),
        ("up", "t.states.first.n >= 0", false),
        ("up", "small(t)", false),
    ];
    for (trace, body, want) in rows {
        assert_eq!(narrows(trace, body), want, "Trace[{trace}] = {body}");
    }
}

#[test]
fn a_world_that_stands_for_the_one_state_of_its_module_is_read_as_that_state() {
    let shelf = "state on: Map[Int, Int]; rule put(k: Int) = { on[k] = k; } rule cut(k: Int) = { on.remove(k); }";
    let lamp = "state lit: Bool = false; rule flip() = { lit = not lit; }";
    let rows = [
        ("put | cut", "w => w.values.all(v => v > 0)", true),
        ("put | cut", "w => w.get(1) != Some(2) and w.on.size < 9", true),
        ("put | cut", "w => w[1] == 1", true),
        // `cut` writes it too.
        ("put", "w => w.values.all(v => v > 0)", false),
        ("put", "w => w[1] == 1", false),
        // Whole, so `flip` counts.
        ("put | cut", "w => w == w", false),
    ];
    for (trace, asks, want) in rows {
        let laws = format!(
            "{shelf} law narrows(t: Trace[{trace}]) = t.states.all({asks});
            law other(t: Trace[put]) = t.steps.all(s => s.after[1] == 1);"
        );
        let p = program(&[("shelf", &laws), ("lamp", lamp)]);
        let found = names(&p, narrowing(&p, law(&p, "shelf.other")));
        assert_eq!(found == ["shelf.narrows"], want, "Trace[{trace}] = {asks}");
    }
}

#[test]
fn a_rule_writes_what_the_rules_it_calls_write() {
    let text = |trace: &str| {
        format!(
            "state n: Int = 0;
            rule inner() = {{ n = 1; }}
            rule outer() = {{ inner(); }}
            rule outermost() = {{ outer(); }}
            rule aside() = {{ }}
            law one(t: Trace[{trace}]) = t.states.all(it.n <= 1);
            law other(t: Trace[aside]) = t.steps.all(it.after.n == it.before.n);"
        )
    };
    // `outermost` is the one that is called from outside, and what it does is what each of the others does.
    for (trace, want) in [("inner | outer | outermost", 1), ("inner", 1), ("outer", 1), ("outermost", 1), ("aside", 0)]
    {
        let p = program(&[("m", &text(trace))]);
        assert_eq!(narrowing(&p, law(&p, "m.other")).len(), want, "Trace[{trace}]");
    }
}

/// A rule that only traced rules call writes nothing that they do not. Whoever else calls it is a writer.
#[test]
fn a_rule_that_only_others_call_is_no_writer_by_itself() {
    let show = "rule show(n: Int) = { keep(n); shown = n; }";
    let rows = [
        ("rule keep(n: Int) = { kept = n; }", "show | again", true),
        ("rule keep(n: Int) = { kept = n; }", "show | again | keep", true),
        ("rule keep(n: Int) = { store(n); } rule store(n: Int) = { kept = n; }", "show | again", true),
        // Somebody outside calls it too.
        ("@why(\"keeps\") @uses(kept.write) pub rule keep(n: Int) = { kept = n; }", "show | again", false),
        ("@on(cli(\"keep\")) rule keep(n: Int) = { kept = n; }", "show | again", false),
        // So does a rule or a task that the law does not trace.
        ("rule keep(n: Int) = { kept = n; } rule side() = { keep(3); }", "show | again", false),
        (
            "rule keep(n: Int) = { kept = n; } rule side() = { deep(); } rule deep() = { keep(3); }",
            "show | again",
            false,
        ),
        ("rule keep(n: Int) = { kept = n; } task later() = { keep(3); }", "show | again", false),
        ("rule keep(n: Int) = { kept = n; } task later() = { keep(3); }", "show | again | later", true),
        // It does not trace the one that calls it.
        ("rule keep(n: Int) = { kept = n; }", "again", false),
    ];
    for (keep, traced, want) in rows {
        let text = format!(
            "use cli; state shown: Int = 0; state kept: Int = 0; {keep} {show} rule again() = {{ shown = kept; }}
            law alike(t: Trace[{traced}]) = t.states.all(w => w.shown == w.kept);
            law other(t: Trace[again]) = t.steps.all(it.after.kept == it.before.kept);"
        );
        let p = program(&[("m", &text)]);
        assert_eq!(names(&p, narrowing(&p, law(&p, "m.other"))) == ["m.alike"], want, "{keep} with {traced}");
        assert_eq!(binds_stored(&p, law(&p, "m.alike")), want, "{keep} with {traced}");
    }
}

/// A rule that the law does not trace, and that calls the one it traces: is the world of that call one where a trace
/// could make it?
#[test]
fn a_caller_that_is_not_traced_may_write_only_what_the_traced_rules_never_look_at() {
    let rows = [
        ("put(1);", true),
        ("for k in [1, 2] { put(k); }", true),
        ("said = said + 1; put(1);", true),
        ("aside(); put(1);", true),
        // The law reads it, itself or through a rule that is not traced either.
        ("put(1); n = 2;", false),
        ("reset(); put(1);", false),
        // `put` reads it in its guard, its body and in what it calls, so it runs in a world that is not finished.
        ("most = 9; put(1);", false),
        ("least = 0; put(1);", false),
        ("step = 5; put(1);", false),
    ];
    for (body, want) in rows {
        let shelf = "
            state n: Int = 0;
            state most: Int = 5;
            state least: Int = 0;
            state step: Int = 1;
            state said: Int = 0;
            @guard(k < most else Full) rule put(k: Int) = { n = n + k * by(); if n < least { n = least; } }
            fn by() -> Int = step;
            rule aside() = { said = 0; }
            rule reset() = { n = 0; }
            rule other() = { most = 5; }
            law kept(t: Trace[put | reset]) = t.states.all(it.n >= 0);
            law few(t: Trace[other]) = t.steps.all(it.after.most == 5);";
        // `reset` is traced here, and not where the row has it called.
        let traced = if body.contains("reset") { shelf.replace("put | reset", "put") } else { shelf.to_string() };
        let p = program(&[("m", &format!("{traced} rule both() = {{ {body} }}"))]);
        assert_eq!(names(&p, narrowing(&p, law(&p, "m.few"))) == ["m.kept"], want, "{body}");
        assert_eq!(binds_stored(&p, law(&p, "m.kept")), want, "{body}");
    }
}

/// The caller stands in another module, as a command does that calls the rules of the document.
#[test]
fn a_caller_of_another_module_does_not_keep_a_law_from_narrowing() {
    let p = program(&[
        ("book", "state cells: Map[Int, Int]; pub rule put(at: Int) = { cells[at] = 1; }"),
        ("command", "use book; state line: Text = \"\"; pub rule type_in(at: Int) = { line = \"\"; book.put(at); }"),
        (
            "laws",
            "use book; use command;
            law ones(t: Trace[book.put]) = t.states.all(it.cells.values.all(v => v == 1));
            law one_more(t: Trace[book.put]) = t.steps.all(it.after.cells.size >= it.before.cells.size);",
        ),
    ]);
    assert_eq!(names(&p, narrowing(&p, law(&p, "laws.one_more"))), ["laws.ones"]);
}

/// A rule that an event calls takes part in the trace of the one that emits it, and still counts by its own name.
#[test]
fn a_writer_that_another_rule_causes_counts_as_a_writer() {
    let text = |trace: &str| {
        format!(
            "event said();
            state n: Int = 0;
            rule say() = {{ said.emit(); }}
            rule shout() = {{ said.emit(); }}
            @on(said) rule hear() = {{ n = 1; }}
            rule aside() = {{ }}
            law one(t: Trace[{trace}]) = t.states.all(it.n <= 1);
            law other(t: Trace[aside]) = t.steps.all(it.after.n == it.before.n);"
        )
    };
    // `shout` causes `hear` too, but what is assumed of a start is what every writer keeps, and `hear` is the writer.
    for (trace, want) in [("hear", 1), ("say | hear", 1), ("say", 0), ("say | shout", 0)] {
        let p = program(&[("m", &text(trace))]);
        assert_eq!(narrowing(&p, law(&p, "m.other")).len(), want, "Trace[{trace}]");
    }
}

#[test]
fn the_rules_an_event_calls_are_caused_by_who_emits_it() {
    let p = program(&[(
        "m",
        "event first(); event second(); event unheard();
        state n: Int = 0;
        rule start() = { middle(); }
        rule middle() = { first.emit(); }
        @on(first) rule one() = { second.emit(); }
        @on(second) rule two() = { n = 2; }
        rule alone() = { unheard.emit(); }
        law l(t: Trace[start]) = t.states.all(it.n >= 0);",
    )]);
    let (_, set) = p.law(law(&p, "m.l")).trace().unwrap();
    let caused: Vec<&str> = p.caused_by(set).iter().map(|r| p.rule(*r).info.name.as_str()).collect();
    assert_eq!(caused, ["start", "one", "two"], "`middle` joins the commit of `start`");
    assert_eq!(p.emitted().len(), 3);
}

#[test]
fn a_law_is_assumed_of_its_own_traces_whatever_else_writes_what_it_reads() {
    let p = program(&[(
        "m",
        "state n: Int = 0;
        rule up() = { n = n + 1; }
        rule down() = { n = n - 1; }
        law of_states(t: Trace[up]) = t.states.all(it.n >= 0);
        law of_steps(t: Trace[up]) = t.steps.all(it.after.n > 0);
        law of_both(t: Trace[up]) = t.steps.all(it.after.n > 0) and t.states.all(it.n >= 0);",
    )]);
    assert_eq!(names(&p, narrowing(&p, law(&p, "m.of_states"))), ["m.of_states"]);
    assert!(narrowing(&p, law(&p, "m.of_steps")).is_empty());
    assert!(narrowing(&p, law(&p, "m.of_both")).is_empty());
}

/// Wherever the laws are written: what counts is whose rules they trace.
#[test]
fn a_law_narrows_the_traces_of_the_modules_whose_rules_it_traces() {
    let p = program(&[
        ("shop", "state stock: Int = 5; pub rule sell() = { stock = stock - 1; }"),
        ("clock", "state ticks: Int = 0; pub rule tick() = { ticks = ticks + 1; }"),
        (
            "laws",
            "use shop; use clock;
            law stock_left(t: Trace[shop.sell]) = t.states.all(it.stock >= 0);
            law time_passes(t: Trace[clock.tick]) = t.states.all(it.ticks >= 0);
            law of_the_shop(t: Trace[shop.sell]) = t.steps.all(it.after.stock < 9);
            law of_both(t: Trace[shop.sell | clock.tick]) = t.steps.all(it.after.stock < 9);",
        ),
    ]);
    assert_eq!(names(&p, narrowing(&p, law(&p, "laws.of_the_shop"))), ["laws.stock_left"]);
    assert_eq!(names(&p, narrowing(&p, law(&p, "laws.of_both"))), ["laws.stock_left", "laws.time_passes"]);
}

#[test]
fn a_stored_world_must_meet_what_every_reached_world_meets() {
    let p = program(&[(
        "m",
        "state n: Int = 0;
        state m: Int = 0;
        rule up() = { n = n + 1; }
        rule both() = { n = 0; m = 1; }
        law kept(t: Trace[up | both]) = t.states.all(it.n >= 0);
        law not_by_both(t: Trace[up]) = t.states.all(it.n >= 0);
        law with_another(t: Trace[both], k: Int) = t.states.all(it.m != k or k < 2);
        law of_steps(t: Trace[up | both]) = t.steps.all(it.after.n >= 0);",
    )]);
    let bound: Vec<&str> = p
        .laws
        .iter()
        .enumerate()
        .filter(|(i, _)| binds_stored(&p, LawId(*i as u32)))
        .map(|(_, l)| l.info.name.as_str())
        .collect();
    assert_eq!(bound, ["kept"]);
}

#[test]
fn a_rule_that_only_rules_call_builds_no_start() {
    let rows = [
        // The program calls `add(1)` and nothing else, so no start has another sum.
        ("rule add(k: Int) = { n = n + k; } pub rule up() = { add(1); }", "up", vec!["up"]),
        ("rule add(k: Int) = { n = n + k; } pub rule up() = { add(1); }", "up | add", vec!["add", "up"]),
        ("rule add(k: Int) = { n = n + k; } rule up() = { add(1); }", "up", vec!["up"]),
        // Nobody calls it, or only itself.
        ("rule add(k: Int) = { n = n + k; } pub rule up() = { n = n + 1; }", "up", vec!["add", "up"]),
        ("rule add(k: 0..=9) = { if k > 0 { add(k - 1); } } pub rule up() = { n = n + 1; }", "up", vec!["add", "up"]),
        // Two that nobody else calls, and what one of them calls.
        (
            "rule c(k: 0..=9) = { if k > 0 { d(k - 1); } } rule d(k: 0..=9) = { c(k); set(k); } \
             rule set(k: Int) = { n = k; } pub rule up() = { n = n + 1; }",
            "up",
            vec!["c", "d", "up"],
        ),
        (
            "rule c(k: 0..=9) = { if k > 0 { d(k - 1); } } rule d(k: 0..=9) = { n = k; c(k); } pub rule up() = { c(3); }",
            "up",
            vec!["up"],
        ),
        // A caller outside has it too.
        (
            "@why(\"adds\") @uses(n.write) pub rule add(k: Int) = { n = n + k; } rule up() = { add(1); }",
            "up",
            vec!["add", "up"],
        ),
        ("@on(cli(\"add\")) rule add(k: Int) = { n = n + k; } pub rule up() = { add(1); }", "up", vec!["add", "up"]),
    ];
    for (rules, traced, want) in rows {
        let text = format!("use cli; state n: Int = 0; {rules} law l(t: Trace[{traced}]) = t.states.all(it.n >= 0);");
        let p = program(&[("m", &text)]);
        let (_, set) = p.law(law(&p, "m.l")).trace().unwrap();
        let mut got: Vec<&str> = start_rules(&p, set).iter().map(|r| p.rule(*r).info.name.as_str()).collect();
        got.sort_unstable();
        assert_eq!(got, want, "{rules} with {traced}");
    }
}

/// The rules that the trace of the law `l` calls, by name.
fn traced(p: &Program) -> Vec<String> {
    let (_, set) = p.law(law(p, "m.l")).trace().unwrap();
    assert!(set.writers.is_empty(), "a finished program has rules only");
    set.rules.iter().map(|r| p.info(DeclRef::Rule(*r)).name.clone()).collect()
}

#[test]
fn a_trace_of_a_state_is_every_rule_from_outside_that_writes_it() {
    let rows = [
        ("rule a() = { n = 1; } rule b() = { k = 1; } fn c() -> Int = n; rule d() = { if n > 1 { k = 2; } }", "a"),
        // One that is only called counts through its callers, one nobody calls by itself.
        ("rule a() = { n = 1; } rule b() = { a(); } rule c() = { b(); } rule d() = { n = 2; }", "c d"),
        ("@why(\"-\") @uses(n.write) pub rule a() = { n = 1; } rule b() = { a(); }", "a b"),
        ("rule a() = { n = 1; } rule b() = { a(); } app Out(rules: [a]);", "a b"),
        // Whoever emits what a listener writes, and the listener, which has a trigger.
        ("event e(); @on(e) rule a() = { n = 1; } rule b() = { e.emit(); }", "a b"),
        ("rule a() = { n = 1; } task ship() = { a(); } rule b() = { ship.start(); } rule c() = { k = 1; }", "b"),
    ];
    for (rules, want) in rows {
        let text = format!("state n: Int = 0; state k: Int = 0; {rules} law l(t: Trace[n]) = t.states.all(it.n < 9);");
        assert_eq!(traced(&program(&[("m", &text)])).join(" "), want, "{rules}");
    }
    // Two states stand for the rules of both.
    let both = "state n: Int = 0; state k: Int = 0; rule a() = { n = 1; } rule b() = { k = 1; } rule c() = { k = n; }";
    let p = program(&[("m", &format!("{both} law l(t: Trace[k | n]) = t.steps.size >= 0;"))]);
    assert_eq!(traced(&p).len(), 3);
    // Rules that call each other end. Of a circle that nobody enters each may be the first that somebody calls, as one
    // that calls itself; what is behind the circle is not.
    let circle =
        "state n: Int = 0; rule a(k: Int) = { n = k; if k > 0 { b(k - 1); } } rule b(k: Int) = { n = n + 1; a(k); }";
    let asks = "law l(t: Trace[n]) = t.states.all(it.n < 9);";
    let p = program(&[("m", &format!("{circle} rule c() = {{ b(3); }} {asks}"))]);
    assert_eq!(traced(&p), ["c"]);
    assert_eq!(names(&p, narrowing(&p, law(&p, "m.l"))), ["m.l"]);
    assert!(!mentions(&p, DeclRef::Law(law(&p, "m.l"))).ints.is_empty());
    assert_eq!(traced(&program(&[("m", &format!("{circle} {asks}"))])), ["a", "b"]);
    let behind = circle.replace("n = k;", "n = k; last();");
    let p = program(&[("m", &format!("{behind} rule last() = {{ n = 0; }} {asks}"))]);
    assert_eq!(traced(&p), ["a", "b"]);
    // Beside rules each is there once, and a state may be of another module.
    let away = "use m; law l(t: Trace[m.add | m.n]) = t.steps.size >= 0;";
    let add = "@why(\"-\") @uses(n.write) pub rule add() = { n = 1; } rule less() = { n = 0; }";
    let p = program(&[("m", &format!("pub state n: Int = 0; {add}")), ("far", away)]);
    let (_, set) = p.law(law(&p, "far.l")).trace().unwrap();
    assert_eq!(set.rules.len(), 2);
}

#[test]
fn a_law_over_the_trace_of_what_it_reads_narrows_every_other() {
    let text = "state n: Int = 0; rule a() = { n = 1; } rule b() = { a(); } rule c() = { n = 2; }
        law l(t: Trace[n]) = t.states.all(it.n < 9);
        law other(t: Trace[c]) = t.steps.all(s => s.after.n > 0);";
    let p = program(&[("m", text)]);
    assert_eq!(names(&p, narrowing(&p, law(&p, "m.other"))), ["m.l"]);
}

/// Who writes each of several states is what is said of it when it is asked for alone, and nobody is left out.
#[test]
fn the_writers_of_each_state_are_those_of_it_alone() {
    let more = "
        state idle: Int = 0;
        rule both(k: Int) = { up(k); flip(); }
        @on(every(1s)) rule reset() = { n = 0; }
    ";
    let p = program(&[("m", &format!("{COUNTER}{more}"))]);
    let states = (0..).map(StateId).take(p.states.len()).collect();
    let each = writers_of_each(&p, &states);
    let named = |rules: &[RuleId]| rules.iter().map(|r| p.rule(*r).info.name.to_string()).collect::<Vec<_>>();
    let [n, on, idle] = ["m.n", "m.on", "m.idle"].map(|name| match p.find_decl(name) {
        Ok(DeclRef::State(s)) => named(&each[&s]),
        other => panic!("{name}: {other:?}"),
    });
    // `up` and `flip` are only called by `both`, which writes it for them.
    assert_eq!([n, on, idle].map(|names| names.join(" ")), ["both reset", "both", ""]);
    for (s, rules) in &each {
        assert_eq!(*rules, writers(&p, &[*s].into()), "{s:?}");
    }
}
