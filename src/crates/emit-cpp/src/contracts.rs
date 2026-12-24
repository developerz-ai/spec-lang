//! `@pre`, `@post` and `old(..)`: what a call owes before its body, and what it promises of what that gave.

use crate::decls::held;
use crate::emit::Fx;
use crate::names::string_literal;
use spec_lang_ir::RuleId;
use spec_lang_lir::node::Expr;
use spec_lang_lir::program::{Contract, Func, Info, Rule};
use std::fmt::Write;

/// Those of a `fn` or a rule.
#[derive(Clone, Copy, Debug)]
pub struct Contracts<'l> {
    pub of: &'l Info,
    pub pre: &'l [Contract],
    pub olds: &'l [(String, Expr)],
    pub post: &'l [Contract],
}

impl<'l> From<&'l Func> for Contracts<'l> {
    fn from(d: &'l Func) -> Self {
        Contracts { of: &d.info, pre: &d.pre, olds: &d.olds, post: &d.post }
    }
}

impl<'l> From<&'l Rule> for Contracts<'l> {
    fn from(d: &'l Rule) -> Self {
        Contracts { of: &d.info, pre: &d.pre, olds: &d.olds, post: &d.post }
    }
}

impl<'l> Contracts<'l> {
    /// What it evaluates.
    pub fn exprs(self) -> impl Iterator<Item = &'l Expr> {
        let conditions = self.pre.iter().chain(self.post).map(|c| &c.cond);
        conditions.chain(self.olds.iter().map(|(_, e)| e))
    }

    /// Before the guards of a rule and the body of a `fn`. `rule`: the one that a trace calls when this one is asked.
    pub fn owes(self, fx: &mut Fx<'_, '_>, rule: Option<RuleId>, out: &mut String) {
        if self.pre.is_empty() {
            return;
        }
        let drawn = rule.map(|r| {
            let name = fx.fresh("drawn");
            let _ = writeln!(out, "const bool {name} = rt::Drawn::is({});", fx.g.rule_const(r));
            format!(", {name}")
        });
        let drawn = drawn.unwrap_or_default();
        for c in self.pre {
            let _ = writeln!(out, "rt::owes({}, {}{drawn});", condition(fx, &c.cond), self.named(&c.text));
        }
    }

    /// Before the body: each `old(..)` as a local.
    pub fn before(self, fx: &mut Fx<'_, '_>, out: &mut String) {
        for (name, e) in self.olds {
            let value = if fx.g.facts.expr(e).can_fail() {
                format!("rt::before({}, {})", fx.thunk(e), self.named("an `old(..)` fails before the body"))
            } else {
                fx.expr(e).at(2)
            };
            let local = fx.declare(name);
            let _ = writeln!(out, "{}const auto {} = {value};", local.mark, local.name);
        }
    }

    /// Behind the body, of `result`, which is what it gave.
    pub fn promises(self, fx: &mut Fx<'_, '_>, result: &str, out: &mut String) {
        fx.push_scope();
        fx.bind("result", result);
        for c in self.post {
            let _ = writeln!(out, "rt::promises({}, {});", condition(fx, &c.cond), self.named(&c.text));
        }
        fx.pop_scope();
    }

    /// `"shop.pay: from != to"`, for the message.
    fn named(self, what: &str) -> String {
        string_literal(&format!("{}: {what}", self.of.qualified))
    }
}

/// One that a failure makes false.
fn condition(fx: &mut Fx<'_, '_>, cond: &Expr) -> String {
    let holds = fx.expr(cond);
    if fx.g.facts.expr(cond).can_fail() { held(&holds).s } else { holds.at(2) }
}
