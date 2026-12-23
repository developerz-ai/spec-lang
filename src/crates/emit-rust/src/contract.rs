//! `@pre`, `@post` and `old(..)` around a body (`rt::contract`), and which of the calls that a trace draws are not made.

use crate::code::{Fx, caught, declared, uses};
use crate::cx::Cx;
use crate::names::ident;
use spec_lang_ir::{RuleId, RuleKind};
use spec_lang_lir::node::Expr;
use spec_lang_lir::{Contract, Info, Lir};
use std::collections::BTreeSet;

/// The rule by whose name a trace draws the call that asks the `@pre` of `r`: itself, or the one with `@idempotent` that
/// it is the first call of. `None` where no trace draws one: a task's is asked when its run has begun.
pub fn drawn_as(lir: &Lir, r: RuleId) -> Option<RuleId> {
    let rule = lir.rule(r);
    let of = rule.first_of.unwrap_or(r);
    let is_drawn = || lir.laws.iter().any(|l| l.traced.contains(&of) || l.start_rules.contains(&of));
    (!rule.pre.is_empty() && rule.kind != RuleKind::Task && is_drawn()).then_some(of)
}

/// The hook of `Program` that a program has in whose traces a `@pre` may rule a drawn call out.
pub fn hook(cx: &Cx<'_>) -> Option<String> {
    let rules = (0..cx.lir.rules.len()).filter_map(|r| drawn_as(cx.lir, RuleId(r as u32)));
    let rules: BTreeSet<RuleId> = rules.collect();
    if rules.is_empty() {
        return None;
    }
    let mut arms: Vec<String> =
        rules.iter().map(|r| format!("Event::{} {{ .. }} => {},", cx.names.event(*r), r.index())).collect();
    let events = (0..cx.lir.rules.len()).filter(|r| crate::kernel::is_event(cx.lir, RuleId(*r as u32))).count();
    if events > rules.len() {
        arms.push("_ => return call(self, event).map(Some),".into());
    }
    Some(format!(
        "fn drawn<T>(&mut self, event: Event, call: impl FnOnce(&mut Self, Event) -> R<T>) -> R<Option<T>> {{ \
         let rule = match &event {{ {} }}; rt::contract::drawn(rule, || call(self, event)) }}",
        arms.join(" ")
    ))
}

impl Fx<'_, '_> {
    /// What a call owes. `drawn`: the rule by whose name a trace draws it.
    pub fn pre(&mut self, info: &Info, pre: &[Contract], drawn: Option<RuleId>) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        if let (Some(rule), false) = (drawn, pre.is_empty()) {
            out.push(format!("let is_drawn = rt::contract::is_drawn({});", rule.index()));
        }
        let ask = if drawn.is_some() { "owed(is_drawn, " } else { "pre(" };
        out.extend(pre.iter().map(|c| self.kept(ask, info, "pre", c)));
        out
    }

    /// What it promises, of the local `result`.
    pub fn post(&mut self, info: &Info, post: &[Contract]) -> Vec<String> {
        post.iter().map(|c| self.kept("post(", info, "post", c)).collect()
    }

    fn kept(&mut self, ask: &str, info: &Info, note: &str, c: &Contract) -> String {
        let held = self.value(&c.cond);
        let what = format!("`@{note}({})` of {}", c.text, info.qualified);
        let holds = if held.fail { format!("rt::holds({})?", caught(&held)) } else { held.seal() };
        format!("rt::contract::{ask}{holds}, {what:?})?;")
    }

    /// What each `old(..)` is before the body, for the lines `after` it.
    pub fn olds(&mut self, info: &Info, olds: &[(String, Expr)], after: &[String]) -> Vec<String> {
        let one = |(name, before): &(String, Expr)| {
            let v = self.value(before);
            let name = ident(name);
            let read = after.iter().any(|line| uses(line, &name));
            let name = if read { name } else { declared(&name, "") };
            let value = match v.fail {
                true => format!("rt::contract::old({}, {:?})?", caught(&v), info.qualified),
                false => v.seal(),
            };
            format!("let {name}: {} = {value};", self.ty(&before.ty))
        };
        olds.iter().map(one).collect()
    }
}
