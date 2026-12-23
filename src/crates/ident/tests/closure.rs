//! What a declaration leans on: everything the program names, however far away.

#![allow(clippy::unwrap_used, clippy::panic)]

mod support;

use spec_lang_ir::{DeclRef, NameTarget, Program};
use std::collections::BTreeSet;
use support::*;

/// What the words of `d` name, but words of a library.
fn named(p: &Program, d: DeclRef) -> BTreeSet<DeclRef> {
    let span = p.info(d).span;
    let within = p.names.iter().filter(|n| n.span.file == span.file && span.lo <= n.span.lo && n.span.hi <= span.hi);
    let decls = within.filter_map(|n| match n.to {
        NameTarget::Decl(to) => (!p.is_word(to) && !p.is_core(p.info(to))).then_some(to),
        NameTarget::Variant(t, _) => Some(DeclRef::Type(t)).filter(|t| !p.is_word(*t) && !p.is_core(p.info(*t))),
        _ => None,
    });
    decls.collect()
}

#[test]
fn every_declaration_named_in_the_corpus_is_reached() {
    let mut checked = 0;
    for (name, dir) in corpus() {
        let p = load(&dir);
        let index = index(&p);
        for d in &index.decls {
            let closure = index.closure(&[d.r]);
            assert_eq!(closure.get(&d.id), Some(&d.body));
            // What it names, and what that names.
            for to in named(&p, d.r).into_iter().flat_map(|to| named(&p, to)) {
                let to = &index.get(to).unwrap().id;
                assert!(closure.contains_key(to), "{name}: {} does not reach {to}", d.name);
                checked += 1;
            }
        }
    }
    assert!(checked > 1000, "only {checked} references");
}

/// `w.far` names a state that no rule of the trace writes: what the law says of it hangs on where it starts.
#[test]
fn a_state_is_reached_through_the_worlds_of_a_trace() {
    let text = "state n: Int = 0;\nstate far: Int = 5;\nrule up() = { n = 1; }\n\
                law low(t: Trace[up]) = t.states.all(w => w.far <= 5);";
    let of = |text: &str| {
        let p = module(text);
        index(&p).closure(&[decl(&p, "low")])
    };
    assert_ne!(of(text), of(&text.replace("= 5;", "= 6;")));
}

#[test]
fn a_change_anywhere_below_shows() {
    let text = "const k: Int = 1;\ntype Small = Int where self < k;\nfn f(s: Small) -> Int = s;\n\
                test t = { assert f(0) == 0; }\nfn apart() -> Int = 2;";
    let of = |text: &str| {
        let p = module(text);
        index(&p).closure(&[decl(&p, "t")])
    };
    let names: Vec<String> = of(text).into_keys().collect();
    assert_eq!(names, ["m.Small", "m.f", "m.k", "m.t"]);
    assert_ne!(of(text), of(&text.replace("k: Int = 1", "k: Int = 2")));
    assert_eq!(of(text), of(&text.replace("Int = 2;", "Int = 3;")));
}

/// A rule set is gone from the IR of a trace, and its name is still in the text.
#[test]
fn a_rule_set_is_reached_through_a_trace() {
    let p = program(&[
        (
            "a",
            "state n: Int = 0;\n@uses(n.write) pub rule up() = { n = 1; }\n@uses(n.write) pub rule down() = { n = 0; }",
        ),
        ("m", "use a;\ntype Change = a.up | a.down;\nlaw small(t: Trace[Change]) = t.states.all(w => w.n < 2);"),
    ]);
    let names: Vec<String> = index(&p).closure(&[decl(&p, "small")]).into_keys().collect();
    assert_eq!(names, ["a.down", "a.n", "a.up", "m.Change", "m.small"]);
}

#[test]
fn what_leans_on_a_declaration_is_what_reaches_it() {
    let p = load(&corpus().pop().unwrap().1);
    let index = index(&p);
    let mut some = 0;
    for to in &index.decls {
        let leaning = index.leaning_on(to.r);
        for from in &index.decls {
            let reaches = index.reached(&[from.r]).iter().any(|d| d.r == to.r);
            assert_eq!(leaning.contains(&from.r), reaches, "{} to {}", from.name, to.name);
            some += usize::from(reaches);
        }
    }
    assert!(some > 2 * index.decls.len(), "{some}");
}
