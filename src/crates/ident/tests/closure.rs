//! What a declaration leans on: everything the program names, however far away.

#![allow(clippy::unwrap_used, clippy::panic)]

mod support;

use spec_lang_view::facts::{Facts, Target};
use std::collections::BTreeSet;
use support::*;

/// Against the reference graph the diagrams are drawn from, which is collected apart from this one.
#[test]
fn every_declaration_named_in_the_corpus_is_reached() {
    let mut checked = 0;
    for (name, dir) in corpus() {
        let p = load(&dir);
        let index = index(&p);
        let facts = Facts::of(&p);
        for d in &facts.decls {
            let closure = index.closure(&[d.r]);
            assert_eq!(closure.get(&index.get(d.r).unwrap().id), Some(&index.get(d.r).unwrap().body));
            // One step in the graph, and one more from there.
            let next = |r: spec_lang_ir::DeclRef| {
                let at = facts.index_of(r).unwrap();
                let to = facts.decls[at].refs.iter().filter_map(|x| match x.to {
                    Target::Decl(i) => Some(facts.decls[i].r),
                    Target::Out => None,
                });
                to.collect::<BTreeSet<_>>()
            };
            for to in next(d.r).into_iter().flat_map(|to| next(to).into_iter().chain([to])) {
                let to = &index.get(to).unwrap().id;
                assert!(closure.contains_key(to), "{name}: {} does not reach {to}", d.name);
                checked += 1;
            }
        }
    }
    assert!(checked > 1000, "only {checked} references");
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
