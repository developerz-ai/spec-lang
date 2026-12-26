//! `@pre`, `@post` and `old(..)`: what is asked before the body runs, what is kept for afterwards, and what is asked of
//! the value it gave. What does not hold stops the call; no failure does, so nothing handles it.

use super::choice::is_never;
use super::known::veiled;
use super::value::Later;
use super::{Code, Sink, thunk};
use crate::names::{pascal, string_literal};
use spec_lang_lir::node::{Expr, ExprKind};
use spec_lang_lir::program::Contract;
use spec_lang_lir::{DTy, LTy, walk};

/// What the evaluator calls the value of the call in a `@post`.
const RESULT: &str = "result";

/// The conditions of a function.
#[derive(Clone, Copy, Debug, Default)]
pub struct Contracts<'l> {
    /// The declaration that a broken one names: of a rule behind `@idempotent` the one that is called.
    pub of: &'l str,
    pub pre: &'l [Contract],
    pub olds: &'l [(String, Expr)],
    pub post: &'l [Contract],
    /// What the body does can call the rule again.
    pub again: bool,
}

impl Code<'_, '_, '_> {
    /// `if (!cond) rt.unowed("m.pay", "from != to");`, for each `@pre`.
    pub fn owes(&mut self, c: &Contracts<'_>) {
        self.asks("pre", "unowed", c.of, c.pre);
    }

    /// `const oldMoves = w.moves;`, for each `old(..)` of the `@post`, two that read alike once.
    pub fn before(&mut self, c: &Contracts<'_>) {
        let mut held: Vec<(String, String)> = Vec::new();
        for (name, value) in c.olds {
            let text = if self.out.plan.facts.expr(value).can_fail() {
                let value = self.thunk(value);
                self.runtime("before", &[string_literal(c.of), value]).s
            } else {
                self.expr(value).s
            };
            let wanted = match &value.kind {
                ExprKind::State(s) => format!("old{}", pascal(self.out.plan.state(*s))),
                ExprKind::Local(n) => format!("old{}", pascal(n)),
                _ => "before".to_string(),
            };
            let bound = match held.iter().find(|(same, _)| *same == text) {
                Some((_, bound)) => bound.clone(),
                None => self.hold(&wanted, &text, None),
            };
            self.bind_as(name, &bound, false);
            held.push((text, bound));
        }
    }

    /// The body, its value held to `check` and to each `@post`, then returned.
    pub fn promised(&mut self, c: &Contracts<'_>, body: &Expr, ty: &LTy, check: Option<&DTy>) {
        if is_never(body) {
            return self.tail(body, Sink::Return);
        }
        let read = *ty != LTy::Unit || c.post.iter().any(|p| walk::mentions(&p.cond, RESULT));
        if read {
            self.let_value(RESULT, ty, check, body, Later { read, assigned: false, owner: None });
        } else {
            self.tail(body, Sink::Discard);
        }
        self.gave(c, read);
    }

    /// The same of a value that the program does not make.
    pub fn promised_of(&mut self, c: &Contracts<'_>, value: String, check: Option<&DTy>) {
        let value = check.into_iter().fold(value, |value, check| self.checked(check, None, value));
        let bound = self.hold(RESULT, &value, None);
        self.bind_as(RESULT, &bound, false);
        self.gave(c, true);
    }

    fn gave(&mut self, c: &Contracts<'_>, read: bool) {
        self.asks("post", "unkept", c.of, c.post);
        let result = if read { self.local(RESULT, c.post[0].span).0 } else { "null".into() };
        self.line(format!("return {result};"));
    }

    fn asks(&mut self, kind: &'static str, stop: &str, of: &str, conditions: &[Contract]) {
        for c in conditions {
            let from = self.position();
            let broken = self.refused(&c.cond);
            let stop = self.runtime(stop, &[string_literal(of), string_literal(&c.text)]).s;
            self.line(format!("if ({broken}) {stop};"));
            self.mark(kind, c.span, from);
            self.assume(&c.cond, true);
        }
    }

    /// Whether the condition says no: a failure while it is evaluated is one.
    pub fn refused(&mut self, cond: &Expr) -> String {
        if self.out.plan.facts.expr(cond).can_fail() {
            let text = self.expr(cond);
            return format!("!{}({})", self.out.rt("holds"), thunk(&text));
        }
        veiled(self.negation(cond)).s
    }
}
