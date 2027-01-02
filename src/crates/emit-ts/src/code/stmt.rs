//! Statements. A block at the end of a function prints as that function's own statements, its `return`s the
//! function's; what follows a statement that never ends is not printed.

use super::choice::{is_long, is_never, is_nothing};
use super::pattern::{blocks_read_subject, reads_subject};
use super::value::{Later, value_at_end};
use super::{Code, guarded, prec};
use crate::names::string_literal;
use spec_lang_emit::Text;
use spec_lang_lir::node::{Block, Expected, Expr, ExprKind, Stmt, StmtArm, StmtKind};
use spec_lang_lir::{LTy, walk};
use spec_lang_syntax::Span;

const CHECKS: &str = "test/support/checks.ts";

/// Where the value of an expression printed as statements goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sink<'s> {
    /// Returned from the function.
    Return,
    /// Assigned to the local of this name, which is declared.
    Into(&'s str),
    /// Nowhere: it is evaluated for what it does.
    Discard,
}

impl Sink<'_> {
    /// What stands before an expression that never gives a value: a function that returns one ends in a `return` for the
    /// linter, which does not see that nothing follows.
    pub(super) fn returns(self) -> &'static str {
        if self == Sink::Return { "return " } else { "" }
    }
}

impl Code<'_, '_, '_> {
    /// A block that is the rest of the function being printed.
    pub fn tail_block(&mut self, b: &Block) {
        self.locals.push();
        self.stmts(&b.stmts);
        self.locals.merge();
        if walk::diverges(&b.stmts) || b.stmts.last().is_some_and(is_endless) {
            return;
        }
        // Every path of a block with a value has left; TypeScript does not see it where a condition says so.
        let end = if b.ty == LTy::Unit { "null".into() } else { self.runtime("unreachable", &[]).s };
        self.line(format!("return {end};"));
    }

    /// `e` as statements, its value given to `sink`.
    pub fn tail(&mut self, e: &Expr, sink: Sink<'_>) {
        match &e.kind {
            ExprKind::Block(b) if sink == Sink::Return => self.tail_block(b),
            ExprKind::Block(b) if matches!(sink, Sink::Into(_)) && value_at_end(b).is_some() => {
                self.opened(e, |c, last| match last {
                    Some(last) => c.tail(last, sink),
                    None => c.sink("null", sink),
                });
            }
            ExprKind::Block(b) if sink == Sink::Discard && !walk::returns(&b.stmts) => {
                self.locals.push();
                self.stmts(&b.stmts);
                self.locals.merge();
            }
            ExprKind::If { cond, then, els }
                if sink == Sink::Discard || is_never(e) || is_long(then) || is_long(els) =>
            {
                self.tail_if(cond, then, els, sink);
            }
            ExprKind::Match { scrutinee, arms } if !reads_subject(arms) => {
                self.unread_subject(scrutinee);
                self.match_arms("", &scrutinee.ty, arms, sink);
            }
            ExprKind::Match { scrutinee, arms } => {
                let subject = self.subject(scrutinee);
                self.match_arms(&subject, &scrutinee.ty, arms, sink);
            }
            // TypeScript sees that nothing follows these.
            ExprKind::Fail { .. } | ExprKind::Hole(_) => {
                let halt = self.expr(e).s;
                self.line(format!("{}{halt};", sink.returns()));
            }
            _ if sink == Sink::Return || is_never(e) => {
                let value = self.expr(e).s;
                if is_never(e) {
                    self.line(format!("return {value};"));
                } else {
                    self.give(value, Some(&e.kind));
                }
            }
            _ if sink == Sink::Discard && is_nothing(e) => {}
            _ => {
                let value = self.expr(e).s;
                self.sink(&value, sink);
            }
        }
    }

    /// The value of a `match` whose first arm takes any and reads nothing of it. A name says nothing when it is evaluated.
    pub(super) fn unread_subject(&mut self, scrutinee: &Expr) {
        if !matches!(scrutinee.kind, ExprKind::Local(_)) {
            self.tail(scrutinee, Sink::Discard);
        }
    }

    /// A value that is no `return`'s goes to `sink`.
    fn sink(&mut self, value: &str, sink: Sink<'_>) {
        match sink {
            Sink::Into(name) => self.line(format!("{name} = {value};")),
            Sink::Return | Sink::Discard => self.line(format!("{};", guarded(value))),
        }
    }

    /// `return value;`, checked as the function's result is; `made` is what the value is.
    pub fn give(&mut self, value: String, made: Option<&ExprKind>) {
        let value = match self.result {
            Some(check) => self.checked(check, made, value),
            None => value,
        };
        self.line(format!("return {value};"));
    }

    fn tail_if(&mut self, cond: &Expr, then: &Expr, els: &Expr, sink: Sink<'_>) {
        let test = self.condition(cond).s;
        self.line(format!("if ({test}) {{"));
        self.branch(Some((cond, true)), |c| c.tail(then, sink));
        if sink == Sink::Return {
            self.line("}");
            self.under(cond, false, |c| c.tail(els, sink));
        } else if sink == Sink::Discard && is_nothing(els) {
            self.line("}");
        } else {
            self.line("} else {");
            self.branch(Some((cond, false)), |c| c.tail(els, sink));
            self.line("}");
        }
    }

    /// What `f` prints, between braces, where the condition was true, or false.
    fn branch(&mut self, when: Option<(&Expr, bool)>, f: impl FnOnce(&mut Self)) {
        self.locals.push();
        self.apart(|c| {
            when.iter().for_each(|(cond, holds)| c.assume(cond, *holds));
            f(c);
        });
        self.locals.pop();
    }

    /// Statements in order, up to the first that never ends.
    pub fn stmts(&mut self, stmts: &[Stmt]) {
        self.first_stmts(stmts.len(), stmts);
    }

    /// The first `n` of the statements of a block, up to the first that never ends.
    pub(super) fn first_stmts(&mut self, n: usize, stmts: &[Stmt]) {
        for (i, s) in stmts.iter().enumerate().take(n) {
            let from = self.lines.len();
            self.stmt(s, &stmts[i + 1..]);
            self.mark("statement", s.span, from);
            if walk::diverges(std::slice::from_ref(s)) {
                return;
            }
        }
    }

    /// Says that the lines since `from` come from the part of the declaration written at `span`.
    pub fn mark(&mut self, kind: &'static str, span: Span, from: usize) {
        let text = self.lines.split_off(from).join("\n");
        let mark = self.out.part(kind, span);
        let marked = self.out.file.marked(mark, &text);
        self.lines.push(marked);
    }

    /// One statement; `later` are those after it in its block.
    fn stmt(&mut self, s: &Stmt, later: &[Stmt]) {
        if let Some(evaluated) = never_past(s) {
            evaluated.iter().for_each(|e| self.tail(e, Sink::Discard));
            return;
        }
        match &s.kind {
            StmtKind::Let { name, mutable, ty, check, value } => {
                // Sets and maps share what a change leaves as it was.
                let owner = self.out.plan.grown.owner(s).filter(|_| matches!(ty, LTy::List(_)));
                let later = Later::of(name, *mutable, later, owner);
                self.let_value(name, ty, check.as_ref(), value, later);
            }
            StmtKind::Assign { place, value } => self.assign(place, value, s.span),
            StmtKind::Mutate { place, op, args, was } => {
                if let Some(was) = was {
                    let later = Later::of(&was.name, false, later, None);
                    self.let_value(&was.name, &was.read.ty, None, &was.read, later);
                }
                self.mutate(place, *op, args, s.span);
            }
            StmtKind::Expr(e) => self.tail(e, Sink::Discard),
            StmtKind::Return(Some(e)) => self.tail(e, Sink::Return),
            StmtKind::Return(None) => self.line("return null;"),
            StmtKind::Assert(e) => {
                let cond = self.expr(e).s;
                let check = self.checks();
                self.line(format!("{check}.assert({cond});"));
            }
            StmtKind::For { var, iter, body, .. } => {
                let items = self.expr(iter).s;
                self.branch(None, |c| {
                    let item = if walk::mentions(body, var) { c.bind(var) } else { c.bind_unused(var) };
                    c.line(format!("for (const {item} of {items}) {{"));
                    c.branch(None, |c| c.in_loop(&body.stmts, |c| c.stmts(&body.stmts)));
                });
                self.line("}");
            }
            StmtKind::While { cond, body } => {
                // Behind a loop that never ends nothing stands.
                let forever = matches!(cond.kind, ExprKind::Bool(true));
                let test = if forever { "true".to_string() } else { self.condition(cond).s };
                let turn = self.runtime("turn", &[]).s;
                self.line(format!("while ({test}) {{\n{turn};"));
                self.branch(Some((cond, true)), |c| c.in_loop(&body.stmts, |c| c.stmts(&body.stmts)));
                self.line("}");
                self.assume(cond, false);
            }
            StmtKind::If { cond, then, els } => self.if_stmt(cond, then, els.as_ref()),
            StmtKind::Match { scrutinee, arms } => self.match_stmt(scrutinee, arms),
            StmtKind::Expect { subject, expect } => {
                let ty = self.out.type_value(&subject.ty);
                let got = self.thunk(subject);
                let check = self.checks();
                let expected = self.expected(expect);
                let method = if matches!(expect, Expected::Value(_)) { "gives" } else { "fails" };
                self.line(format!("{check}.{method}({ty}, {got}, {expected});"));
            }
        }
    }

    fn match_stmt(&mut self, scrutinee: &Expr, arms: &[StmtArm]) {
        self.locals.push();
        if blocks_read_subject(arms) {
            let subject = self.subject(scrutinee);
            self.match_blocks(&subject, &scrutinee.ty, arms);
        } else {
            if !matches!(scrutinee.kind, ExprKind::Local(_)) {
                self.tail(scrutinee, Sink::Discard);
            }
            self.match_blocks("", &scrutinee.ty, arms);
        }
        self.locals.merge();
    }

    /// What the arms of a `match` read: a name, or the value held under one.
    pub(super) fn subject(&mut self, scrutinee: &Expr) -> String {
        let value = self.unknown(scrutinee).s;
        match &scrutinee.kind {
            ExprKind::Local(n) if self.local(n, scrutinee.span).0 == value => value,
            _ => self.hold_subject(&value, &scrutinee.ty),
        }
    }

    fn if_stmt(&mut self, cond: &Expr, then: &Block, els: Option<&Block>) {
        let test = self.condition(cond).s;
        self.line(format!("if ({test}) {{"));
        self.branch(Some((cond, true)), |c| c.stmts(&then.stmts));
        match els.map(|b| (b, b.stmts.as_slice())) {
            None => self.line("}"),
            Some((_, [Stmt { kind: StmtKind::If { cond: next, then, els }, .. }])) if !is_never(next) => {
                self.line("} else");
                self.under(cond, false, |c| c.if_stmt(next, then, els.as_ref()));
            }
            Some((b, _)) => {
                self.line("} else {");
                self.branch(Some((cond, false)), |c| c.stmts(&b.stmts));
                self.line("}");
            }
        }
        // Only one way leads on from here where the other never ends.
        if walk::diverges(&then.stmts) {
            self.assume(cond, false);
        }
        if els.is_some_and(|b| walk::diverges(&b.stmts)) {
            self.assume(cond, true);
        }
    }

    /// What a test says a call ends with, as the arguments of `check.gives` or `check.fails`.
    pub fn expected(&mut self, expect: &Expected) -> String {
        match expect {
            Expected::Value(want) => self.thunk(want),
            Expected::Fail { name, args } if args.is_empty() => string_literal(name),
            Expected::Fail { name, args } => format!("{}, () => [{}]", string_literal(name), self.list(args)),
        }
    }

    fn checks(&mut self) -> &'static str {
        self.out.file.namespace(CHECKS, "check");
        "check"
    }
}

/// `() => value`.
pub fn thunk(value: &Text) -> String {
    format!("() => {}", guarded(&value.at(prec::ARROW)))
}

/// `while true`, which only a `return` leaves.
pub(super) fn is_endless(s: &Stmt) -> bool {
    matches!(&s.kind, StmtKind::While { cond, .. } if matches!(cond.kind, ExprKind::Bool(true)))
}

/// What a statement evaluates, when the last of it never gives a value: the statement itself is never reached.
fn never_past(s: &Stmt) -> Option<&[Expr]> {
    match &s.kind {
        StmtKind::Let { value: e, .. }
        | StmtKind::Assign { value: e, .. }
        | StmtKind::Assert(e)
        | StmtKind::For { iter: e, .. }
        | StmtKind::While { cond: e, .. }
        | StmtKind::If { cond: e, .. }
        | StmtKind::Match { scrutinee: e, .. } => is_never(e).then(|| std::slice::from_ref(e)),
        StmtKind::Mutate { args, .. } => args.iter().position(is_never).map(|i| &args[..=i]),
        // An expression is printed as what it is; a test step expects its subject to fail.
        StmtKind::Expr(_) | StmtKind::Return(_) | StmtKind::Expect { .. } => None,
    }
}
