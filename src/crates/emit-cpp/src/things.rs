//! What the rules of a program are about (`rt/close.hpp`): each type by which a state is kept and that a traced rule takes
//! is one kind of things. Which type a parameter has does not hang on the law, so the program has one list of them.

use crate::emit::Gen;
use spec_lang_ir::laws::Thing;
use spec_lang_ir::{RuleId, StateId};
use spec_lang_lir::{LTy, Law, Lir};
use std::fmt::Write;

/// The states of each kind, once.
fn all(lir: &Lir) -> Vec<&Thing> {
    let mut out: Vec<&Thing> = Vec::new();
    for thing in lir.laws.iter().flat_map(|l| &l.things) {
        if out.iter().all(|t| t.states != thing.states) {
            out.push(thing);
        }
    }
    out
}

fn number(lir: &Lir, thing: &Thing) -> Option<usize> {
    all(lir).iter().position(|t| t.states == thing.states)
}

/// The numbers of those that a law is about, in its order; `None` where it is about nothing.
pub fn of(lir: &Lir, law: &Law) -> Option<String> {
    let kinds: Vec<String> = law.things.iter().filter_map(|t| number(lir, t)).map(|n| n.to_string()).collect();
    (!kinds.is_empty()).then(|| kinds.join(", "))
}

/// The number of the kind that this parameter takes.
pub fn kind(lir: &Lir, rule: RuleId, param: usize) -> Option<usize> {
    let mut things = lir.laws.iter().flat_map(|l| &l.things);
    things.find(|t| t.params.contains(&(rule, param))).and_then(|t| number(lir, t))
}

/// `suite.things = ..;`, of a program that has any.
pub fn keys(g: &Gen<'_>) -> String {
    let all = all(g.lir);
    if all.is_empty() {
        return String::new();
    }
    let mut out = String::from(
        "suite.things = []([[maybe_unused]] const World& world, int kind) {\nstd::vector<rt::Dyn> keys;\nswitch (kind) {\n",
    );
    for (i, thing) in all.iter().enumerate() {
        let _ = writeln!(out, "case {i}:");
        thing.states.iter().for_each(|s| out.push_str(&each(g, *s)));
        out.push_str("break;\n");
    }
    out + "default:\nbreak;\n}\nreturn keys;\n};\n"
}

fn each(g: &Gen<'_>, s: StateId) -> String {
    let field = g.state_field(s);
    match g.lir.state(s).ty {
        LTy::Map(..) => format!("for (const auto& [key, value] : world.{field}) keys.push_back(rt::Dyn{{key}});\n"),
        _ => format!("for (const auto& key : world.{field}) keys.push_back(rt::Dyn{{key}});\n"),
    }
}
