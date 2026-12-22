//! The choices that a declaration makes in its own text, and which way each went in a run.

use spec_lang_engine::watch::{Came, Place, place};
use spec_lang_ir::visit::{walk_expr, walk_stmts_in_expr};
use spec_lang_ir::*;
use spec_lang_syntax::Span;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Access,
    Guard,
    If,
    While,
    Arm,
    /// A comparison that no branch asks: what it gives is part of the answer.
    Compare,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Access => "access",
            Kind::Guard => "guard",
            Kind::If => "if",
            Kind::While => "while",
            Kind::Arm => "arm",
            Kind::Compare => "compare",
        }
    }
}

/// One choice, or one part of it.
#[derive(Clone, Debug)]
pub(super) struct Point {
    pub(super) kind: Kind,
    /// What is asked, as it is written.
    pub(super) span: Span,
    asks: Asks,
    /// The choice that it is part of, by its number.
    pub(super) within: Option<usize>,
}

#[derive(Clone, Copy, Debug)]
enum Asks {
    Choice(Place),
    /// An arm of a `match`: a run is told only of the one it takes.
    Arm(Place),
    /// An operand of a choice, or a comparison.
    Part(Place),
}

impl Point {
    /// `None`: it was not asked, or came out both ways in one run.
    pub(super) fn held(&self, came: &Came) -> Option<bool> {
        let ways = |yes: bool, no: bool| (yes != no).then_some(yes);
        match self.asks {
            Asks::Choice(at) => came.choices.get(&at).and_then(|w| ways(w.yes, w.no)),
            Asks::Arm(at) => Some(came.choices.contains_key(&at)),
            Asks::Part(at) => came.parts.get(&at).and_then(|w| ways(w.yes, w.no)),
        }
    }
}

/// The choices of `d` in the order of the text, each before the parts it is made of.
pub(super) fn points(p: &Program, d: DeclRef) -> Vec<Point> {
    let mut out = Vec::new();
    let (access, guards, body) = match d {
        DeclRef::Fn(f) => (&p.func(f).access, &[][..], &p.func(f).body),
        DeclRef::Rule(r) => (&p.rule(r).access, &p.rule(r).guards[..], &p.rule(r).body),
        _ => return out,
    };
    access.iter().for_each(|g| choice(&mut out, Kind::Access, &g.cond));
    guards.iter().for_each(|g| choice(&mut out, Kind::Guard, &g.cond));
    let arm = |out: &mut Vec<Point>, at: Span, pattern: Span| {
        out.push(Point { kind: Kind::Arm, span: pattern, asks: Asks::Arm(place(at)), within: None });
    };
    let expr = |out: &mut Vec<Point>, e: &Expr| match &e.kind {
        ExprKind::If { cond, .. } => choice(out, Kind::If, cond),
        ExprKind::Match { arms, .. } => arms.iter().for_each(|a| arm(out, a.span, a.span)),
        _ => {}
    };
    let stmt = |out: &mut Vec<Point>, s: &Stmt| match &s.kind {
        StmtKind::If { cond, .. } => choice(out, Kind::If, cond),
        StmtKind::While { cond, .. } => choice(out, Kind::While, cond),
        StmtKind::Match { arms, .. } => arms.iter().for_each(|a| arm(out, a.span, a.span)),
        _ => {}
    };
    if let Some(e) = body.expr() {
        walk_expr(p, e, &mut |e| expr(&mut out, e));
        walk_stmts_in_expr(p, e, &mut |s| stmt(&mut out, s));
        let mut others = Vec::new();
        walk_expr(p, e, &mut |e| links(&mut others, Kind::Compare, None, e));
        others.retain(|x| !out.iter().any(|y| y.span == x.span));
        out.extend(others);
    }
    // The choices themselves are found in two walks.
    let mut order: Vec<usize> = (0..out.len()).collect();
    order.sort_by_key(|i| (out[out[*i].within.unwrap_or(*i)].span.lo, out[*i].within.is_some(), out[*i].span.lo));
    let new = |old: usize| order.iter().position(|i| *i == old);
    order.iter().map(|i| Point { within: out[*i].within.and_then(new), ..out[*i].clone() }).collect()
}

/// A choice, and what it is made of where that is more than one thing.
fn choice(out: &mut Vec<Point>, kind: Kind, cond: &Expr) {
    let at = out.len();
    out.push(Point { kind, span: cond.span, asks: Asks::Choice(place(cond.span)), within: None });
    let parts = operands(cond);
    let is_one = parts.len() == 1;
    for part in parts {
        match &part.kind {
            ExprKind::Compare(_, rest) if rest.len() > 1 => links(out, kind, Some(at), part),
            _ if is_one => {}
            _ => out.push(Point { kind, span: part.span, asks: Asks::Part(place(part.span)), within: Some(at) }),
        }
    }
}

/// What `and`, `or` and `implies` join, a `not` before them left out.
fn operands(e: &Expr) -> Vec<&Expr> {
    match &e.kind {
        ExprKind::Binary(BinOp::And | BinOp::Or | BinOp::Implies, l, r) => [operands(l), operands(r)].concat(),
        ExprKind::Unary(UnOp::Not, x) if operands(x).len() > 1 => operands(x),
        _ => vec![e],
    }
}

/// The links of a comparison, `a < b <= c` has two; outside of a choice those that an edge lies between.
fn links(out: &mut Vec<Point>, kind: Kind, within: Option<usize>, e: &Expr) {
    let ExprKind::Compare(first, rest) = &e.kind else { return };
    let mut left = first.span;
    for (op, right) in rest {
        if within.is_some() || matches!(op, CmpOp::Lt | CmpOp::Le | CmpOp::Gt | CmpOp::Ge) {
            let span = Span::new(left.file, left.lo, right.span.hi);
            out.push(Point { kind, span, asks: Asks::Part(place(right.span)), within });
        }
        left = right.span;
    }
}
