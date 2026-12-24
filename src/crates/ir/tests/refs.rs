//! The reference graph, against the recorded names: one is read off the IR, the other is what resolution wrote down.

#![allow(clippy::unwrap_used, clippy::panic)]

mod support;

use spec_lang_ir::laws::from_outside;
use spec_lang_ir::refs::{RefKind, Target, decl_refs, refs_of, world_reads};
use spec_lang_ir::*;
use std::collections::BTreeSet;
use support::programs;

fn module(text: &str) -> Program {
    load_sources(vec![("m".into(), "m.slg".into(), text.into())]).unwrap_or_else(|e| panic!("{}", e.render()))
}

/// The declarations that the text of `d` names, its own name apart; a variant names its type. Of the words of libraries
/// the types and functions, the pretend of a `@given`, and the function that says when a trigger is due: a note and a
/// handler are in no table of the graph.
fn named(p: &Program, d: DeclRef) -> BTreeSet<DeclRef> {
    let decls = p.names.iter().filter(|n| p.is_of(d, n.span)).filter_map(|n| match n.to {
        // `@on(daily(3h))`: what is due next is asked of the function behind the trigger.
        NameTarget::Decl(DeclRef::Note(n)) if let Meaning::Timer(next) = p.note(n).meaning => Some(DeclRef::Fn(next)),
        NameTarget::Decl(to) => {
            (matches!(to, DeclRef::Type(_) | DeclRef::Fn(_) | DeclRef::Pretend(_)) || !p.is_word(to)).then_some(to)
        }
        NameTarget::Variant(t, _) => Some(DeclRef::Type(t)),
        _ => None,
    });
    decls.filter(|to| *to != d).collect()
}

/// The rules of the rule sets among `named`.
fn rules_of(p: &Program, named: &BTreeSet<DeclRef>) -> BTreeSet<DeclRef> {
    let sets = named.iter().filter_map(|d| match d {
        DeclRef::Type(t) => Some(&p.ty(*t).def),
        _ => None,
    });
    sets.filter_map(|def| if let TypeDef::Rules(set) = def { Some(&set.rules) } else { None })
        .flatten()
        .map(|r| DeclRef::Rule(*r))
        .collect()
}

#[test]
fn the_graph_is_what_the_words_say() {
    let mut refs = 0;
    for p in programs() {
        // The words that a use of a kind leans on are its own and those of the template.
        let whole = |d: &&DeclRef| p.expansion(**d).is_none();
        for d in p.modules.iter().skip(1).flat_map(|m| &m.decls).filter(whole) {
            let name = p.qualified(p.info(*d));
            let named = named(&p, *d);
            let to = refs_of(&p, *d).into_iter().filter_map(|r| match r.to {
                Target::Decl(to) => Some(to),
                Target::Out => None,
            });
            let own = |to: &DeclRef| p.info(*to).module != ModuleId(0) && to != d;
            let graph: BTreeSet<DeclRef> = to.filter(own).collect();
            let rules = rules_of(&p, &named);
            // The state that has the name of a type is named by it.
            let use_of = |to: &DeclRef| {
                p.expansion(*to).and_then(Expansion::decl).filter(|d| p.info(*d).name == p.info(*to).name)
            };
            // `Trace[lines]` of a state stands for rules that no word of the law names.
            let of_state = matches!(d, DeclRef::Law(_)) && named.iter().any(|to| matches!(to, DeclRef::State(_)));
            let outside = if of_state { from_outside(&p) } else { BTreeSet::new() };
            for to in &graph {
                let is_traced = matches!(to, DeclRef::Rule(r) if outside.contains(r));
                let is_named = named.contains(to) || use_of(to).is_some_and(|d| named.contains(&d));
                // Which member `x.f()` calls only a type tells, so each of that name is in the graph.
                let is_member = p.info(*to).owner.is_some();
                assert!(
                    is_named || is_member || is_traced || rules.contains(to),
                    "{name}: no word names {}",
                    p.info(*to).name
                );
            }
            // A rule set is gone from the IR of a trace, and an effect of `@uses` is not in the IR of a body.
            // A word may be named in a note alone, `@store(file("x"))`, which is data.
            for to in named.difference(&graph).filter(|to| own(to) && !p.is_word(**to)) {
                let set = matches!(to, DeclRef::Type(t) if matches!(p.ty(*t).def, TypeDef::Rules(_)));
                // The name of a use that is a type and a state leads to the type, in `@uses(Pos.write)` too.
                let is_rows = p.expansion(*to).is_some_and(|x| {
                    x.parts.iter().any(|(role, part)| role.is_empty() && matches!(part, DeclRef::State(_)))
                });
                let effect = is_rows || matches!(to, DeclRef::State(_) | DeclRef::Event(_) | DeclRef::Handler(_));
                // `Taken.status` names the use too, and leans on that part. In `@uses(Seat.puts.write)` that is an effect.
                let leans = |part: &DeclRef| graph.contains(part) || part != to && named.contains(part);
                let of_part = p.expansion(*to).is_some_and(|x| x.parts.iter().any(|(_, part)| leans(part)));
                // Where a note may stand is said in words.
                let place = matches!(to, DeclRef::Kind(_));
                // `Span.until(3)`: the call names the type to find its member.
                let owner = graph.iter().any(|d| p.info(*d).owner.map(DeclRef::Type) == Some(*to));
                assert!(set || effect || of_part || place || owner, "{name}: {} is not in the graph", p.info(*to).name);
            }
            refs += graph.len();
        }
    }
    assert!(refs > 1000, "only {refs} references");
}

/// `-> fail Full;` names the error, whatever data it carries.
#[test]
fn an_error_that_is_expected_by_name_is_a_reference() {
    let p = module(
        "type Full(left: Int);\n@guard(n > 0 else Full(n))\nrule take(n: Int) = { }\n\
         test none_left = { take(0) -> fail Full; }\n",
    );
    let [test, full] = ["none_left", "Full"].map(|name| p.find_decl(name).unwrap());
    assert!(decl_refs(&p)[&test].contains(&full));
}

#[test]
fn a_declaration_does_not_lean_on_itself() {
    let p = module("fn down(n: Int) -> Int = if n <= 0 then 0 else down(n - 1);\n");
    let down = p.find_decl("down").unwrap();
    assert_eq!(refs_of(&p, down)[0].to, Target::Decl(down));
    assert!(decl_refs(&p)[&down].is_empty());
}

#[test]
fn a_write_is_a_reference() {
    let p = module("state n: Int = 0;\nstate m: List[Int] = [];\nrule up() = { n = 1; m.push(2); }\n");
    let up = p.find_decl("up").unwrap();
    let states = ["n", "m"].map(|s| p.find_decl(s).unwrap());
    let kinds: Vec<(RefKind, Target)> = refs_of(&p, up).into_iter().map(|r| (r.kind, r.to)).collect();
    assert_eq!(kinds, states.map(|s| (RefKind::Writes, Target::Decl(s))));
    assert_eq!(decl_refs(&p)[&up], states.into());
}

/// The run reads the key of an entry that a note names, so a rule leans on what stands in it.
#[test]
fn a_key_in_a_note_is_a_reference() {
    let p = module(
        "const HOME: Int = 7;\nstate next: Int = 0;\nstate m: Map[Int, Int];\n\
         @uses(m[HOME].write, m[next + 1].write)\nrule put(n: Int) = { m[n] = 1; }\n",
    );
    let put = p.find_decl("put").unwrap();
    let found = ["HOME", "next"].map(|s| p.find_decl(s).unwrap());
    assert!(found.iter().all(|d| decl_refs(&p)[&put].contains(d)));
    assert!(refs_of(&p, put).iter().any(|r| r.kind == RefKind::Reads && r.to == Target::Decl(found[1])));
}

#[test]
fn a_world_of_a_trace_is_read_by_the_name_of_a_state() {
    let p = module(
        "state n: Int = 0;\nstate far: Int = 5;\ntype Row(far: Int);\nrule up() = { n = 1; }\n\
         fn small(t: Trace[up]) -> Bool = t.states.all(it.n <= 1);\nfn of(r: Row) -> Int = r.far;\n\
         law low(t: Trace[up]) = small(t) and t.states.all(w => of(Row(w.far)) > 0);\n",
    );
    let reads = |name: &str| {
        let states = world_reads(&p, p.find_decl(name).unwrap());
        states.into_iter().map(|s| p.state(s).info.name.as_str()).collect::<Vec<_>>()
    };
    assert_eq!(reads("small"), ["n"]);
    assert_eq!(reads("low"), ["far"]);
    assert!(reads("of").is_empty(), "a field of a record is no state");
    assert!(decl_refs(&p)[&p.find_decl("low").unwrap()].contains(&p.find_decl("far").unwrap()));
}
