//! What a call of a rule and a start of a task can fail with is what they do fail with: said of a `pub` rule, and of an
//! `else` behind it. The check reads the notes alone, so here every small mix of them is written, and each is run with
//! numbers that bring out what it has.

#![allow(clippy::panic, clippy::unwrap_used)]

use spec_lang_check::{CheckFailure, check, lint};
use spec_lang_engine::{Halt, Interp, Value};
use spec_lang_ir::{RuleId, load_sources};
use spec_lang_types::Checked;
use std::collections::BTreeSet;

type Names = BTreeSet<String>;

struct Shape {
    notes: String,
    /// `b` is not given: its default is worked out by whoever asks.
    by_default: bool,
    is_task: bool,
}

fn shapes() -> Vec<Shape> {
    let keys =
        ["", "@idempotent(a)\n", "@idempotent((a, b))\n", "@idempotent(10 mod b)\n", "@idempotent((a, b, 10 mod b))\n"];
    let access = ["", "@access(a > 0 else Stranger)\n"];
    let guards = ["", "@guard(b != 1 else Early)\n", "@guard(b > 1 else Worth(10 mod b))\n"];
    let mut out = Vec::new();
    for (key, access) in keys.iter().flat_map(|k| access.map(|a| (k, a))) {
        for (guard, by_default, is_task) in guards.iter().flat_map(|g| [0, 1, 2, 3].map(|i| (g, i & 1 > 0, i & 2 > 0)))
        {
            out.push(Shape { notes: format!("{key}{access}{guard}"), by_default, is_task });
        }
    }
    out
}

/// Each shape as `of<i>`, and `asks<i>`, which calls or starts it. `notes` stands before that one.
fn program(shapes: &[Shape], notes: impl Fn(usize) -> String) -> String {
    let mut text = String::from("state heard: Int = 0;\n");
    for (i, s) in shapes.iter().enumerate() {
        let (kind, start) = if s.is_task { ("task", ".start") } else { ("rule", "") };
        let (default, given) = if s.by_default { (" = 10 mod a", "") } else { ("", ", b: b") };
        text += &s.notes;
        text += &format!("{kind} of{i}(a: Int, b: Int{default}) = {{ if a == 2 {{ fail Bad; }} hear(b); }}\n");
        text += &format!("{}rule asks{i}(a: Int, b: Int) = {{ of{i}{start}(a{given}); }}\n", notes(i));
        text += &format!("rule handles{i}(a: Int, b: Int) = {{ asks{i}(a, b: b) else (); }}\n");
    }
    text + "rule hear(n: Int) = { heard = heard + n; }\n"
}

fn checked(text: String) -> Result<Checked, Box<CheckFailure>> {
    let loaded = load_sources(vec![("m".into(), "m.slg".into(), text)]);
    check(loaded.unwrap_or_else(|f| panic!("{}", f.render())))
}

/// What a `pub` rule that asks for each shape is told to say.
fn said(shapes: &[Shape]) -> Vec<Names> {
    let mut out = vec![Names::new(); shapes.len()];
    for e in checked(program(shapes, |_| "pub ".into())).unwrap_err().errors {
        // What it writes is not said either, and is not asked for here.
        if e.code == "E-EFFECT-UNDECLARED" {
            continue;
        }
        assert_eq!(e.code, "E-FAIL-UNDECLARED", "{e:?}");
        let i: usize = e.decl.as_ref().unwrap().strip_prefix("m.asks").unwrap().parse().unwrap();
        let names = e.message.strip_prefix("it can fail with ").unwrap().strip_suffix(" and does not say so").unwrap();
        out[i] = names.split(", ").map(String::from).collect();
    }
    out
}

/// What it fails with: each call in a world of its own, and then all of them in one.
fn seen(p: &Checked, i: usize) -> Names {
    let name = format!("asks{i}");
    let rule = RuleId(p.prog.rules.iter().position(|r| r.info.name == name).unwrap() as u32);
    let calls: Vec<(i128, i128)> = (0..=3).flat_map(|a| (0..=3).map(move |b| (a, b))).collect();
    let mut out = Names::new();
    for world in calls.chunks(1).chain([&calls[..]]) {
        let mut run = Interp::new(p).unwrap();
        for (a, b) in world {
            match run.call_rule(rule, &[], vec![Some(Value::Int(*a)), Some(Value::Int(*b))]) {
                Ok(_) => {}
                Err(Halt::Fail(f)) => _ = out.insert(f.name.to_string()),
                Err(other) => panic!("{name}({a}, {b}): {other:?}"),
            }
        }
    }
    out
}

#[test]
fn what_is_said_of_a_call_and_of_a_start_is_what_they_fail_with() {
    let shapes = shapes();
    let said = said(&shapes);
    let note = |i: usize| match said[i].iter().cloned().collect::<Vec<_>>().join(", ") {
        none if none.is_empty() => none,
        all => format!("@fails({all})\n"),
    };
    let p = checked(program(&shapes, note)).unwrap_or_else(|f| panic!("{:?}", f.errors));
    let warned = lint(&p.prog, &p.typed);
    let (mut never, mut by_start) = (0, Names::new());
    for (i, s) in shapes.iter().enumerate() {
        let (seen, about) = (seen(&p, i), format!("{}{}", s.notes, if s.is_task { "task" } else { "rule" }));
        assert!(seen.is_subset(&said[i]), "{about}: fails with {seen:?}, and only {:?} is said", said[i]);
        // A default makes one `b` of each `a`: not every mix comes.
        assert!(s.by_default || seen == said[i], "{about}: {:?} is said, and it fails with {seen:?} only", said[i]);
        let is_told =
            |code: &str, decl: String| warned.iter().any(|d| d.code == code && d.decl.as_ref() == Some(&decl));
        assert_eq!(is_told("W-LINT-DEAD-ELSE", format!("m.handles{i}")), said[i].is_empty(), "{about}");
        assert!(!is_told("W-LINT-FAIL-UNUSED", format!("m.asks{i}")), "{about}");
        never += usize::from(said[i].is_empty());
        by_start.extend(said[i].iter().filter(|_| s.is_task).cloned());
    }
    assert!(never > 0, "none is without a failure");
    assert_eq!(by_start, ["DivByZero", "KeyReused", "Stranger"].map(String::from).into(), "of a start");
}
