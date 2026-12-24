//! What the rules of a program are about (`rt::close`): each type by which a state is kept and that a traced rule takes is
//! one kind of `Thing`. Which type a parameter has does not hang on the law, so the program has one list of them.

use crate::cx::Cx;
use spec_lang_ir::RuleId;
use spec_lang_ir::laws::Thing;
use spec_lang_lir::{LTy, Law, Lir};
use std::collections::BTreeSet;

/// Each kind once, with the parameters of all laws that take one.
pub fn all(lir: &Lir) -> Vec<Thing> {
    let mut out: Vec<Thing> = Vec::new();
    for thing in lir.laws.iter().flat_map(|l| &l.things) {
        match out.iter_mut().find(|t| t.states == thing.states) {
            Some(known) => {
                let more: BTreeSet<(RuleId, usize)> = known.params.iter().chain(&thing.params).copied().collect();
                known.params = more.into_iter().collect();
            }
            None => out.push(thing.clone()),
        }
    }
    out
}

/// The numbers of those that a law is about, in its order.
pub fn of(lir: &Lir, law: &Law) -> Vec<usize> {
    let all = all(lir);
    law.things.iter().filter_map(|thing| all.iter().position(|t| t.states == thing.states)).collect()
}

/// The number of the kind that this parameter takes.
pub fn kind(things: &[Thing], rule: RuleId, param: usize) -> Option<usize> {
    things.iter().position(|t| t.params.contains(&(rule, param)))
}

/// `Thing`, of a program that has any.
pub fn declared(cx: &Cx<'_>, things: &[Thing]) -> Option<String> {
    let key = |thing: &Thing| match thing.states.first().map(|s| &cx.lir.state(*s).ty) {
        Some(LTy::Map(key, _) | LTy::Set(key)) => cx.ty(key, None),
        _ => spec_lang_lir::pending::UNPRINTED.into(),
    };
    let kinds: Vec<String> = things.iter().enumerate().map(|(i, thing)| format!("Of{i}({}),", key(thing))).collect();
    let says =
        "/// What a call of a rule is about: a value by which a state is kept.\n#[derive(Clone, Debug, PartialEq)]";
    (!kinds.is_empty()).then(|| format!("{says}\npub enum Thing {{ {} }}", kinds.join(" ")))
}

/// `Program::things`, of a program that has any.
pub fn keys(cx: &Cx<'_>, things: &[Thing]) -> String {
    if things.is_empty() {
        return String::new();
    }
    let keys = |s: &spec_lang_ir::StateId| {
        let keys = if matches!(cx.lir.state(*s).ty, LTy::Map(..)) { "keys" } else { "iter" };
        format!("world.{}.{keys}()", cx.names.state(*s))
    };
    let arm = |(i, thing): (usize, &Thing)| {
        let mut states = thing.states.iter().map(keys);
        let first = states.next().unwrap_or_default();
        let all = states.fold(first, |all, next| format!("{all}.chain({next})"));
        format!("{i} => {all}.cloned().map(Thing::Of{i}).collect(),")
    };
    let arms: Vec<String> = things.iter().enumerate().map(arm).collect();
    format!(
        "fn things(world: &World, kind: usize) -> Vec<Thing> {{ match kind {{ {} _ => Vec::new(), }} }}",
        arms.join(" ")
    )
}
