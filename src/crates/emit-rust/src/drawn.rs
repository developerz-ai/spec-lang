//! The calls that a trace draws and nobody makes: whoever draws one is its caller, and keeps the rule's own `@pre`
//! (`rt::contract`), and hands on only what somebody owns (`rt::owned`).

use crate::cx::Cx;
use crate::names::params;
use spec_lang_ir::{RuleId, RuleKind, StateId};
use spec_lang_lir::{Lir, Param};
use std::collections::{BTreeMap, BTreeSet};

/// The rules that a trace may draw a call of.
fn all(lir: &Lir) -> BTreeSet<RuleId> {
    lir.laws.iter().flat_map(|l| l.traced.iter().chain(&l.start_rules)).copied().collect()
}

/// The rule by whose name a trace draws the call that asks the `@pre` of `r`: itself, or the one with `@idempotent` that
/// it is the first call of. `None` where no trace draws one: a task's is asked when its run has begun.
pub fn drawn_as(lir: &Lir, r: RuleId) -> Option<RuleId> {
    let rule = lir.rule(r);
    let of = rule.first_of.unwrap_or(r);
    (!rule.pre.is_empty() && rule.kind != RuleKind::Task && all(lir).contains(&of)).then_some(of)
}

/// The names of the parameters that take a value from each ledger.
fn wanted(ps: &[Param]) -> BTreeMap<StateId, Vec<String>> {
    let mut out: BTreeMap<StateId, Vec<String>> = BTreeMap::new();
    for (p, name) in ps.iter().zip(params(ps)) {
        if let Some(ledger) = p.owned {
            out.entry(ledger).or_default().push(name);
        }
    }
    out
}

/// What the draw of a call takes from the ledgers before it draws anything else: the statements, and for each parameter
/// `own T` its value.
pub fn owned(cx: &Cx<'_>, ps: &[Param]) -> (Vec<String>, Vec<Option<String>>) {
    let mut before: Vec<String> =
        wanted(ps).keys().map(|s| format!("let mut {0} = m.world.{0}.clone();", cx.names.state(*s))).collect();
    let mut values = Vec::new();
    for (i, p) in ps.iter().enumerate() {
        values.push(p.owned.map(|s| {
            before.push(format!("let owned{i} = rt::owned::one(&mut {}, draw.rng)?;", cx.names.state(s)));
            format!("owned{i}")
        }));
    }
    (before, values)
}

/// The hooks of `Program` for them, where the program has such a rule.
pub fn hooks(cx: &Cx<'_>) -> Vec<String> {
    let lir = cx.lir;
    let handing: Vec<(RuleId, BTreeMap<StateId, Vec<String>>)> =
        all(lir).into_iter().map(|r| (r, wanted(&lir.rule(r).params))).filter(|(_, w)| !w.is_empty()).collect();
    let mut out: Vec<String> = Vec::new();
    if !handing.is_empty() {
        let enough = |(s, names): (&StateId, &Vec<String>)| match names.len() {
            1 => format!("!self.world.{}.is_empty()", cx.names.state(*s)),
            n => format!("self.world.{}.len() >= {n}", cx.names.state(*s)),
        };
        let arm = |(r, w): &(RuleId, BTreeMap<StateId, Vec<String>>)| {
            format!("{} => {},", r.index(), w.iter().map(enough).collect::<Vec<_>>().join(" && "))
        };
        let arms: Vec<String> = handing.iter().map(arm).collect();
        out.push(format!(
            "fn may_call(&self, rule: usize) -> bool {{ match rule {{ {} _ => true }} }}",
            arms.join(" ")
        ));
    }
    let asked: BTreeSet<RuleId> = (0..lir.rules.len()).filter_map(|r| drawn_as(lir, RuleId(r as u32))).collect();
    let mut steps = Vec::new();
    if !handing.is_empty() {
        let arm = |(r, w): &(RuleId, BTreeMap<StateId, Vec<String>>)| {
            let ps = &lir.rule(*r).params;
            let names: Vec<String> = w.values().flatten().cloned().collect();
            let rest = if names.len() < ps.len() { ", .." } else { "" };
            let has = |(s, names): (&StateId, &Vec<String>)| {
                format!("rt::owned::has(&self.world.{}, &[{}])", cx.names.state(*s), names.join(", "))
            };
            let has: Vec<String> = w.iter().map(has).collect();
            format!("Event::{} {{ {}{rest} }} => {},", cx.names.event(*r), names.join(", "), has.join(" && "))
        };
        let arms: Vec<String> = handing.iter().map(arm).collect();
        let rest = other_events(cx, handing.len(), "_ => true,");
        steps.push(format!("let is_owned = match &event {{ {} {rest} }};", arms.join(" ")));
        steps.push("if !is_owned { return Ok(None); }".into());
    }
    if asked.is_empty() {
        steps.push("call(self, event).map(Some)".into());
    } else {
        let arm = |r: &RuleId| format!("Event::{} {{ .. }} => {},", cx.names.event(*r), r.index());
        let arms: Vec<String> = asked.iter().map(arm).collect();
        let rest = other_events(cx, asked.len(), "_ => return call(self, event).map(Some),");
        steps.push(format!("let rule = match &event {{ {} {rest} }};", arms.join(" ")));
        steps.push("rt::contract::drawn(rule, || call(self, event))".into());
    }
    if !handing.is_empty() || !asked.is_empty() {
        out.push(format!(
            "fn drawn<T>(&mut self, event: Event, call: impl FnOnce(&mut Self, Event) -> R<T>) -> R<Option<T>> {{ {} }}",
            steps.join(" ")
        ));
    }
    out
}

/// `arm`, for the events that `arms` arms before it leave.
fn other_events<'a>(cx: &Cx<'_>, arms: usize, arm: &'a str) -> &'a str {
    let events = (0..cx.lir.rules.len()).filter(|r| crate::kernel::is_event(cx.lir, RuleId(*r as u32))).count();
    if events > arms { arm } else { "" }
}
