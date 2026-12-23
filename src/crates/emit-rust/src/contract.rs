//! `@pre`, `@post` and `old(..)` around a body (`rt::contract`).

use crate::code::{Fx, caught, declared, uses};
use crate::names::ident;
use spec_lang_ir::RuleId;
use spec_lang_lir::node::Expr;
use spec_lang_lir::{Contract, Info};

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
