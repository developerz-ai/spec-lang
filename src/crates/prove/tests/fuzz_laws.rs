//! Random small programs with laws. Whatever `prove` says of a law is held against what `test` finds, and against every
//! trace there is: the worlds are small enough to look at all of them.
//!
//! `FUZZ=5000 cargo test --release -p spec-lang-prove --test fuzz_laws` tries more programs, `FUZZ_FROM=5000` others.
#![allow(clippy::unwrap_used, clippy::panic, clippy::print_stdout)]

use spec_lang_lir::CheckKind;
use spec_lang_lir::eval::{Config, Status, run_all};
use spec_lang_lir::facts::Facts;
use spec_lang_prove::law::{Searched, Standing, laws, prove, search};
use spec_lang_prove::run::{self, Options, declarations};
use spec_lang_world::Rng;
use spec_lang_world::stack::with_stack;
use std::collections::BTreeMap;
use support::{Writer, from_env, loaded};

mod support;

/// Calls in a trace of `test`.
const STEPS: u32 = 8;

fn statements(w: &mut Writer, deep: u32) -> String {
    let names = ["a", "n", "m.size", "(m[a] else 0)", "m.values.sum()"];
    let one = |w: &mut Writer| match w.below(if deep > 0 { 8 } else { 6 }) {
        // Now and then a call that no step comes of: a promise is broken, or nobody wrote what is called.
        _ if w.below(24) == 0 => w.one(&["some(a);", "n = later(a);"]).to_string(),
        _ if w.below(6) == 0 => written_elsewhere(w, &names),
        0 | 1 => format!("n = ({}).max(0).min(4);", w.sum(&names, 1, false)),
        2 => format!("m[a] = ({}).max(0).min(2);", w.sum(&names, 1, false)),
        3 => "m.remove(a);".to_string(),
        4 => format!("if {} {{ fail Late; }}", w.truth(&names, 1)),
        5 if deep > 0 => "bump(a);".to_string(),
        5 => "bump(a) else ();".to_string(),
        _ => {
            let when = w.truth(&names, 1);
            format!("if {when} {{ {} }} else {{ {} }}", statements(w, deep - 1), statements(w, deep - 1))
        }
    };
    (0..=w.below(2)).map(|_| one(w)).collect::<Vec<_>>().join(" ")
}

/// A write that does not stand where it happens: by `keep`, a function that the rule holds, or before a failure that is
/// handled here.
fn written_elsewhere(w: &mut Writer, names: &[&str]) -> String {
    let (x, when) = (w.sum(names, 1, false), w.truth(names, 1));
    let of_two = format!("(if {when} then keep else plain)({x});");
    let ways = [
        format!("keep({x});"),
        format!("for x in [a, {x}] {{ keep(x); }}"),
        "for x in m.keys { keep(x); }".to_string(),
        "n = m.keys.map(keep).size.min(4);".to_string(),
        "n = given(keep, a).max(0).min(4);".to_string(),
        "for x in m.keys { given(keep, x); }".to_string(),
        "for x in m.keys { [keep][0](x); }".to_string(),
        "m[a] = m.keys.map(x => { n = 4; if x > 0 { fail Late; } return x; }).size.min(2) else 0;".to_string(),
        "for x in m.keys { put(x) else (); }".to_string(),
        of_two,
    ];
    let way = w.below(ways.len() as u64) as usize;
    ways[way].clone()
}

/// What a law says of a state, where `k` is a key.
fn of_state(w: &mut Writer, at: &str, k: &str) -> String {
    let names: Vec<String> =
        ["n", "m.size", "m.values.sum()"].iter().map(|x| format!("{at}.{x}")).chain([k.into()]).collect();
    let mut names: Vec<&str> = names.iter().map(String::as_str).collect();
    let (there, member) = (format!("({k} in {at}.m)"), format!("{at}.m[{k}]"));
    match w.below(6) {
        0 => format!("{at}.n <= {}", w.below(6)),
        1 => format!("{at}.m.values.sum() <= {}", w.below(8)),
        2 => format!("({there} implies {member} <= {})", w.below(4)),
        // It fails where the key is not there.
        3 => format!("({member} >= {})", w.below(2)),
        _ => {
            names.extend(["1", "2"]);
            w.truth(&names, 1)
        }
    }
}

fn of_step(w: &mut Writer, traced: &str) -> String {
    let (before, after) = (of_state(w, "s.before", "k"), of_state(w, "s.after", "k"));
    match w.below(6) {
        0 => format!("s.reply.is(Err(_)) implies s.before == s.after or {after}"),
        1 if traced.contains("bump") => format!("s.event.is(bump(a)) implies s.after.n >= a or {before}"),
        2 => format!("s.reply.is(Ok(_)) implies {after}"),
        3 => "s.before.m.values.sum() <= s.after.m.values.sum() or s.after.m.size <= s.before.m.size".to_string(),
        4 => format!("s.before.n {} s.after.n or {after}", w.one(&["<=", ">=", "=="])),
        _ => format!("{before} implies {after}"),
    }
}

fn program(w: &mut Writer) -> String {
    let guard = |w: &mut Writer| format!("@guard({} else No)\n", w.truth(&["a", "n", "m.size", "(m[a] else 0)"], 1));
    let rule = |head: &str, guard: String, body: String| {
        format!("@why(\"w\")\n@uses(n.write, m.write)\n{guard}{head}(a: 0..=2) = {{ {body} }}\n")
    };
    let bump = format!("n = ({}).max(0).min(4);", w.sum(&["a", "n"], 1, false));
    let bump = rule("pub rule bump", guard(w), bump);
    let again = w.one(&["@idempotent(a)\n", "", "", ""]).to_string();
    let held = "let keep = x => { n = kept(x); return x; }; let plain = x => x;";
    let r = rule("pub rule r", again + &guard(w), format!("{held} {}", statements(w, 1)));
    let traced = |w: &mut Writer| w.one(&["bump", "r", "bump | r", "bump | r"]).to_string();
    let mut out = format!("state n: 0..=4 = {};\nstate m: Map[0..=2, 0..=2];\n{bump}{r}", w.below(3));
    out += "fn later(a: Int) -> 0..=4 = ?later;\n@pre(a > 0)\nfn some(a: Int) -> Int = a;\n";
    out += "fn kept(x: Int) -> 0..=4 = x.max(0).min(4);\nfn given(f: Int -> Int, x: Int) -> Int = f(x);\n";
    out += "@uses(n.write)\nrule put(x: Int) = { n = x.max(0).min(4); if x > 1 { fail Late; } }\n";
    // With a parameter, or without one.
    let (k, with) = w.pick(&[("k", ", k: 0..=2"), ("2", "")]);
    for name in ["one", "two"] {
        let says = of_state(w, "s", k);
        out += &format!("law {name}(t: Trace[{}]{with}) = t.states.all(s => {says});\n", traced(w));
    }
    let of = traced(w);
    out + &format!("law three(t: Trace[{of}], k: 0..=2) = t.steps.all(s => {});\n", of_step(w, &of))
}

#[test]
fn what_is_said_of_a_law_is_what_every_trace_says() {
    let (from, count) = (from_env("FUZZ_FROM", 0), from_env("FUZZ", 40));
    let known = with_stack(|| {
        let mut known: BTreeMap<&str, u32> = BTreeMap::new();
        for n in from..from + count {
            let began = std::time::Instant::now();
            for level in levels(n) {
                *known.entry(level).or_default() += 1;
            }
            // Seen when the test takes too long.
            println!("{:>7.1?}  program {n}", began.elapsed());
        }
        known
    });
    println!("{count} programs: {known:?}");
    // A writer whose laws are all false, or all open, would try nothing.
    for level in ["proven", "refuted"] {
        assert!(known.get(level).is_some_and(|n| u64::from(*n) * 4 > count), "{known:?} in {count} programs");
    }
}

/// How each law of program `n` is known, after it was held against the others who know.
fn levels(n: u64) -> Vec<&'static str> {
    let text = program(&mut Writer { rng: Rng::new(n) });
    let (checked, lir) = loaded(n, &text);
    let config = Config { seed: n + 1, steps: STEPS, jobs: 1, ..Config::default() };
    let tested = run_all(&lir, config).into_iter().filter(|o| o.kind == CheckKind::Law);
    let tested: BTreeMap<String, _> = tested.map(|o| (o.name.clone(), o)).collect();
    let options = Options { steps: 400, stops: true, ..Options::default() };
    let facts = Facts::of(&lir);
    let mut out = Vec::new();
    let claims = run::prove(&checked.prog, &lir, &declarations(&checked.prog, &lir), options).unwrap();
    for r in prove(&checked.prog, &lir, &laws(&checked.prog, &lir), &claims, options) {
        let what = format!("{n}: law {}: {:?}\n{text}", r.name, r.standing);
        assert_eq!(r.wrong, Vec::<String>::new(), "{what}");
        assert_eq!(r.refused, Vec::<String>::new(), "{what}");
        assert!(!r.unsound && r.broke.is_empty(), "{:?}: {what}", r.broke);
        let holds = match &r.standing {
            Standing::Proven { .. } => true,
            Standing::Bounded { bound, .. } => bound.closed || bound.steps >= STEPS,
            Standing::Refuted(_) | Standing::Unknown { .. } => false,
        };
        let found = &tested[&r.name];
        // `test` asks a law that rules a start out with a few values of its parameters: it may let one in that has none.
        let exact = lir.law(r.law).starts_under.iter().all(|k| lir.law(*k).others().next().is_none());
        assert!(!holds || !exact || found.status == Status::Pass, "{what}\n{:?}", found.diag);
        match search(&checked.prog, &lir, &facts, r.law, options) {
            Some(Searched::Held(bound)) => {
                assert!(!matches!(r.standing, Standing::Refuted(_)), "{bound}: {what}");
            }
            Some(Searched::Broken(b)) => {
                assert!(matches!(r.standing, Standing::Refuted(_)), "{b:?}: {what}");
            }
            None => {}
        }
        out.push(r.standing.as_str());
    }
    out
}
