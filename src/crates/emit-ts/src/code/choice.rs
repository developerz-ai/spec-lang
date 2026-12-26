//! Choices as expressions: `and`, `or`, `implies`, `else`, `is`, `match`, and a block used as a value.

use super::expr::conditional;
use super::pattern::{reads_subject, takes_the_rest};
use super::{Code, Sink, all_of, prec};
use spec_lang_emit::Text;
use spec_lang_lir::node::{Arm, Block, Expr, ExprKind, Logic, Pat, PatStep, PathStep, Stmt, StmtKind};
use spec_lang_lir::{LTy, Prim, walk};

impl Code<'_, '_, '_> {
    pub(super) fn logic(&mut self, op: Logic, left: &Expr, right: &Expr) -> Text {
        let l = if op == Logic::Implies { self.negation(left) } else { self.expr(left) };
        // What never runs is not printed, as in an `if`: the left side may have come to a literal by its parts.
        match (op, l.s.as_str()) {
            (Logic::And, "true") | (Logic::Or | Logic::Implies, "false") => return self.expr(right),
            (Logic::And, "false") | (Logic::Or | Logic::Implies, "true") => return l,
            _ => {}
        }
        let r = self.under(left, op != Logic::Or, |c| c.condition(right));
        // `a && b || c` is parenthesised, as a reader wants it.
        let or = |l: String| Text::new(format!("{l} || {}", r.at(prec::AND + 1)), prec::OR);
        match op {
            Logic::And => Text::new(format!("{} && {}", l.at(prec::AND), r.at(prec::AND)), prec::AND),
            Logic::Or | Logic::Implies => or(l.at(prec::AND + 1)),
        }
    }

    /// `value else fallback`.
    pub(super) fn otherwise(&mut self, value: &Expr, fallback: &Expr, unwrap: bool) -> Text {
        let can_fail = |e: &Expr| self.out.plan.facts.expr(e).can_fail();
        let fails = can_fail(value);
        if !fails && !unwrap {
            return self.expr(value);
        }
        // Of `none` alone TypeScript knows no type, and nothing is asked of it.
        if unwrap && matches!(value.kind, ExprKind::None) {
            return self.expr(fallback);
        }
        // `m[k] else ..`, where nothing but the key can be missing.
        if let ExprKind::Prim { op: Prim::MapIndex, args, .. } = &value.kind
            && !unwrap
            && let [map, key] = args.as_slice()
            && !can_fail(map)
            && !can_fail(key)
        {
            let there = format!("{}.get({})", self.expr(map).at(prec::CALL), self.expr(key).s);
            let fallback = self.thunk(fallback);
            return self.runtime("someOr", &[there, fallback]);
        }
        let given = if fails { self.thunk(value) } else { self.expr(value).s };
        let fallback = self.thunk(fallback);
        let call = match (unwrap, fails) {
            (true, false) => "someOr",
            (true, true) => "someOrElse",
            (false, _) => "orElse",
        };
        self.runtime(call, &[given, fallback])
    }

    pub(super) fn is(&mut self, value: &Expr, pat: &Pat) -> Text {
        let tested = !pat.takes_all();
        // Every value is of the pattern: one that is there already is not even read.
        if !tested && root_of(value).is_some() {
            return all_of(Vec::new());
        }
        // One test reads the value once, so it can stand where the test reads it.
        let once =
            matches!(pat.steps.as_slice(), [PatStep::Tag { .. } | PatStep::Event { .. } | PatStep::Equals { .. }]);
        let subject = if once { Some(self.unknown(value).at(prec::CALL)) } else { self.settled(value) };
        if let Some(subject) = subject {
            self.locals.push();
            let conds = self.pattern(&subject, &value.ty, pat).tests;
            self.locals.pop();
            return all_of(conds);
        }
        let value_text = self.expr(value).s;
        let ty = self.out.type_text(&value.ty);
        self.locals.push();
        let subject = self.locals.fresh(if tested { "subject" } else { "_subject" });
        let conds = self.pattern(&subject, &value.ty, pat).tests;
        self.locals.pop();
        let holds = all_of(conds).at(prec::ARROW);
        Text::new(format!("(({subject}: {ty}) => {holds})({value_text})"), prec::CALL)
    }

    /// The text of a value that can be read again for nothing: a local, a state, or a field of one.
    pub(super) fn settled(&mut self, e: &Expr) -> Option<String> {
        root_of(e).map(|_| self.expr(e).s).filter(|text| !self.is_narrowed(text))
    }

    pub(super) fn block_expr(&mut self, b: &Block) -> Text {
        match b.stmts.as_slice() {
            [] => Text::atom("null"),
            [Stmt { kind: StmtKind::Return(Some(x)), .. }] => self.expr(x),
            _ => self.called(&b.ty, |c| c.tail_block(b)),
        }
    }

    /// A chain of conditionals, when the arms read the subject from its path; else statements in a function.
    pub(super) fn match_expr(&mut self, scrutinee: &Expr, arms: &[Arm], ty: &LTy) -> Text {
        let subject = if self.stays(scrutinee, arms) { self.settled(scrutinee) } else { None };
        let Some(subject) = subject else {
            return self.called(ty, |c| {
                if !reads_subject(arms) {
                    c.tail(scrutinee, Sink::Discard);
                    return c.match_arms("", &scrutinee.ty, arms, Sink::Return);
                }
                let value = c.unknown(scrutinee).s;
                let subject = c.hold_subject(&value, &scrutinee.ty);
                c.match_arms(&subject, &scrutinee.ty, arms, Sink::Return);
            });
        };
        let mut chain: Vec<(Text, Text)> = Vec::new();
        let mut last = None;
        let before = self.known.clone();
        let rest = takes_the_rest(self.out.plan.lir, arms.iter().map(|a| &a.pat));
        for (i, arm) in arms.iter().enumerate() {
            self.locals.push();
            let conds = self.pattern(&subject, &scrutinee.ty, &arm.pat).tests;
            let value = self.apart(|c| {
                c.assume_pattern(&subject, &arm.pat, true);
                c.expr(&arm.value)
            });
            self.assume_pattern(&subject, &arm.pat, false);
            self.locals.pop();
            if conds.is_empty() || rest == Some(i) {
                last = Some(value);
                break;
            }
            chain.push((all_of(conds), value));
        }
        self.known = before;
        let last = last.unwrap_or_else(|| self.runtime("noMatch", &[]));
        chain.into_iter().rev().fold(last, |els, (cond, value)| conditional(&cond, &value, &els))
    }

    /// Whether what the arms bind can be read from the subject's path for as long as an arm runs: no arm writes the
    /// subject, and none makes a function that would read a binding after something else wrote it, or where TypeScript has
    /// forgotten of which variant the part is that it stands in.
    pub(super) fn stays(&self, scrutinee: &Expr, arms: &[Arm]) -> bool {
        let Some(root) = root_of(scrutinee) else { return false };
        if arms.iter().any(|arm| is_forgotten(scrutinee, arm)) {
            return false;
        }
        let facts = &self.out.plan.facts;
        let fixed = match &root.kind {
            ExprKind::Local(n) => self.locals.lookup(n).is_some_and(|l| !l.data.assigned),
            _ => false,
        };
        fixed
            || arms.iter().all(|arm| {
                let does = facts.expr(&arm.value);
                let written = match &root.kind {
                    ExprKind::Local(n) => does.locals_written.contains(n),
                    ExprKind::State(s) => does.writes.contains(s),
                    _ => true,
                };
                !written && !keeps_a_binding(arm)
            })
    }
}

/// The local or the state a chain of field reads starts from.
fn root_of(e: &Expr) -> Option<&Expr> {
    match &e.kind {
        ExprKind::Local(_) | ExprKind::State(_) => Some(e),
        ExprKind::Field { recv, .. } | ExprKind::WorldState { recv, .. } => root_of(recv),
        _ => None,
    }
}

/// Whether the arm has a function, which somebody else calls, read a field of a variant that is not the subject itself.
fn is_forgotten(scrutinee: &Expr, arm: &Arm) -> bool {
    let is_whole = matches!(scrutinee.kind, ExprKind::Local(_));
    let parts = arm.pat.steps.iter().filter_map(|s| match s {
        PatStep::Bind { name, path, .. } => {
            let inside = path.iter().skip(usize::from(is_whole));
            inside.into_iter().any(|step| matches!(step, PathStep::VariantField { .. })).then_some(name)
        }
        _ => None,
    });
    let parts: Vec<&String> = parts.collect();
    let mut reads = false;
    walk::exprs(&arm.value, &mut |x| {
        let is_later = matches!(
            x.kind,
            ExprKind::Lambda(_)
                | ExprKind::Else { .. }
                | ExprKind::TryCall(_)
                | ExprKind::CallRule { .. }
                | ExprKind::Step { .. }
                | ExprKind::Await { .. }
                | ExprKind::Look { .. }
                | ExprKind::All { .. }
                | ExprKind::Race { .. }
        );
        reads |= is_later && parts.iter().any(|name| walk::mentions(x, name));
    });
    reads
}

/// Whether the arm makes a function that reads what its pattern binds.
fn keeps_a_binding(arm: &Arm) -> bool {
    let binds = |n: &String| arm.pat.steps.iter().any(|s| matches!(s, PatStep::Bind { name, .. } if name == n));
    let mut kept = false;
    walk::exprs(&arm.value, &mut |x| {
        if let ExprKind::Lambda(l) = &x.kind {
            kept |= l.captures.iter().any(|(n, _)| binds(n));
        }
    });
    kept
}

/// Whether an expression is better printed as statements than as one expression.
pub(super) fn is_long(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Block(b) => !matches!(b.stmts.as_slice(), [] | [Stmt { kind: StmtKind::Return(Some(_)), .. }]),
        ExprKind::Match { .. } => true,
        ExprKind::If { then, els, .. } => is_long(then) || is_long(els),
        _ => false,
    }
}

/// `()` or an empty block: nothing to evaluate.
pub(super) fn is_nothing(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Unit => true,
        ExprKind::Block(b) => b.stmts.is_empty(),
        _ => false,
    }
}

pub(super) fn is_never(e: &Expr) -> bool {
    e.ty == LTy::Never
}
