//! Statements. A block at the end of a function prints as that function's own statements, its `return`s the
//! function's; what follows a statement that never ends is not printed.

use super::choice::{is_long, is_never, is_nothing};
use super::known::is_literal;
use super::pattern::reads_subject;
use super::{Code, guarded, prec};
use crate::names::string_literal;
use spec_lang_emit::Text;
use spec_lang_lir::node::{Block, Expected, Expr, ExprKind, Stmt, StmtKind};
use spec_lang_lir::{LTy, walk};
use spec_lang_syntax::Span;

const CHECKS: &str = "test/support/checks.ts";

/// Where the value of an expression printed as statements goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sink {
    /// Returned from the function.
    Return,
    /// Nowhere: it is evaluated for what it does.
    Discard,
}

impl Sink {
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
        if b.ty == LTy::Unit && !walk::diverges(&b.stmts) {
            self.line("return null;");
        }
    }

    /// `e` as statements, its value given to `sink`.
    pub fn tail(&mut self, e: &Expr, sink: Sink) {
        match &e.kind {
            ExprKind::Block(b) if sink == Sink::Return => self.tail_block(b),
            ExprKind::Block(b) if !walk::returns(&b.stmts) => {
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
                // The first arm takes any value. A name says nothing when it is evaluated.
                if !matches!(scrutinee.kind, ExprKind::Local(_)) {
                    self.tail(scrutinee, Sink::Discard);
                }
                self.match_arms("", arms, sink);
            }
            ExprKind::Match { scrutinee, arms } => {
                let value = self.unknown(scrutinee).s;
                let subject = match &scrutinee.kind {
                    ExprKind::Local(n) if self.local(n, scrutinee.span).0 == value => value,
                    _ => self.hold("subject", &value, None),
                };
                self.match_arms(&subject, arms, sink);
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
            _ if is_nothing(e) => {}
            _ => {
                let does = self.expr(e).s;
                self.line(format!("{};", guarded(&does)));
            }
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

    fn tail_if(&mut self, cond: &Expr, then: &Expr, els: &Expr, sink: Sink) {
        let test = self.expr(cond).s;
        self.line(format!("if ({test}) {{"));
        self.branch(Some((cond, true)), |c| c.tail(then, sink));
        if sink == Sink::Return {
            self.line("}");
            self.under(cond, false, |c| c.tail(els, sink));
        } else if is_nothing(els) {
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
        for (i, s) in stmts.iter().enumerate() {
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
                let made = self.expr(value).s;
                let made = check.iter().fold(made, |made, check| self.checked(check, Some(&value.kind), made));
                let after = walk::locals(later);
                let assigned = *mutable && after.written.contains(name);
                let bound = if after.read.contains(name) {
                    self.bind_var(name, assigned)
                } else {
                    self.bind_unread(name, assigned)
                };
                let ty = if assigned || needs_annotation(value) {
                    format!(": {}", self.out.type_text(ty))
                } else {
                    String::new()
                };
                self.line(format!("{} {bound}{ty} = {made};", if assigned { "let" } else { "const" }));
                // The type of `const x = 1n` is `1n`; a `let` narrows only where its type is a union.
                if is_literal(value) && (!assigned || matches!(value.kind, ExprKind::Bool(_))) {
                    self.learn(bound, made, true);
                }
            }
            StmtKind::Assign { place, value } => self.assign(place, value, s.span),
            StmtKind::Mutate { place, op, args } => self.mutate(place, *op, args, s.span),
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
                    c.branch(None, |c| c.stmts(&body.stmts));
                });
                self.line("}");
            }
            StmtKind::While { cond, body } => {
                let test = self.expr(cond).s;
                let turn = self.runtime("turn", &[]).s;
                self.line(format!("while ({test}) {{\n{turn};"));
                self.branch(Some((cond, true)), |c| c.stmts(&body.stmts));
                self.line("}");
                self.assume(cond, false);
            }
            StmtKind::If { cond, then, els } => self.if_stmt(cond, then, els.as_ref()),
            StmtKind::Match { .. } => self.out.unsupported(s.span, "a `match` whose arms are statements"),
            StmtKind::Expect { subject, expect } => {
                let ty = self.out.type_value(&subject.ty);
                let got = thunk(&self.expr(subject));
                let check = self.checks();
                let expected = self.expected(expect);
                let method = if matches!(expect, Expected::Value(_)) { "gives" } else { "fails" };
                self.line(format!("{check}.{method}({ty}, {got}, {expected});"));
            }
        }
    }

    fn if_stmt(&mut self, cond: &Expr, then: &Block, els: Option<&Block>) {
        let test = self.expr(cond).s;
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
            Expected::Value(want) => thunk(&self.expr(want)),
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

/// A value whose TypeScript type a `const` would not infer as the program's.
fn needs_annotation(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::List(xs) => xs.is_empty(),
        ExprKind::None | ExprKind::Lambda(_) => true,
        _ => false,
    }
}
