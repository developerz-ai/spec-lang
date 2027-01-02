//! `E-VACUOUS` for what decides or changes nothing whatever the values are: an `if` whose two sides are one, a write of
//! what is there already, and one that the next write replaces before anything reads it. A write that a flow judges
//! says something by itself: it is a move, legal or not, and the time of an `after:` begins with it.

use crate::dropped::{Acts, changes};
use crate::effects::direct;
use spec_lang_diag::Diag;
use spec_lang_ir::visit::{
    exprs_of, walk_block, walk_blocks, walk_blocks_in_expr, walk_expr, walk_stmts_in_block, walk_stmts_in_expr,
};
use spec_lang_ir::{
    Block, Callee, DeclRef, Expr, ExprKind, Place, PlaceRoot, PlaceStep, Program, Reach, Stand, Stmt, StmtKind,
};
use spec_lang_syntax::Span;
use spec_lang_syntax::lexer::are_one;

pub(crate) fn check_vacuous(acts: &Acts<'_>) -> Vec<Diag> {
    let (p, stands) = (acts.p, acts.p.stands());
    let mut out = Vec::new();
    for d in p.own() {
        let decl = p.qualified(p.info(d));
        let mut found = |x: Option<Diag>| out.extend(x.map(|x| x.with_decl(decl.clone())));
        for e in exprs_of(p, d) {
            walk_expr(p, e, &mut |e| found(sides_of(p, e)));
            walk_blocks_in_expr(p, e, &mut |b| {
                b.stmts.iter().enumerate().for_each(|(i, _)| found(lost(acts, &stands, &b.stmts[i..])))
            });
            walk_stmts_in_expr(p, e, &mut |s| found(statement(p, &stands, s)));
        }
        if let DeclRef::Test(t) = d {
            walk_block(p, &p.test(t).body, &mut |e| found(sides_of(p, e)));
            walk_blocks(p, &p.test(t).body, &mut |b| {
                b.stmts.iter().enumerate().for_each(|(i, _)| found(lost(acts, &stands, &b.stmts[i..])))
            });
            walk_stmts_in_block(p, &p.test(t).body, &mut |s| found(statement(p, &stands, s)));
        }
    }
    out
}

fn sides_of(p: &Program, e: &Expr) -> Option<Diag> {
    let ExprKind::If { cond, then, els } = &e.kind else { return None };
    if matches!(then.kind, ExprKind::Hole { .. }) || !is_same(p, then.span, els.span) {
        return None;
    }
    let d = Diag::error("E-VACUOUS", e.span, "both sides are one, so the condition decides nothing");
    Some(if calls_a_rule(p, cond) { d } else { d.with_edit(e.span, p.snippet(then.span)) })
}

fn statement(p: &Program, stands: &[Stand], s: &Stmt) -> Option<Diag> {
    match &s.kind {
        StmtKind::Assign { place, value }
            if is_same(p, place.span, value.span)
                && !calls_a_rule(p, value)
                && !stands.iter().any(|s| s.reach(p, place) == Reach::Field) =>
        {
            let what = format!("`{}` is what is there already: this changes nothing", p.snippet(value.span));
            Some(Diag::error("E-VACUOUS", s.span, what).with_edit(s.span, ""))
        }
        StmtKind::If { then: Block { span: then, stmts }, els: Some(els), .. }
            if !stmts.is_empty() && is_same(p, *then, els.span) =>
        {
            Some(Diag::error("E-VACUOUS", s.span, "both sides are one, so the condition decides nothing"))
        }
        _ => None,
    }
}

/// Whether two places of the source say one thing, comments included. Nothing shadows, so one text names one thing.
fn is_same(p: &Program, a: Span, b: Span) -> bool {
    a != b && are_one(p.snippet(a), p.snippet(b))
}

fn calls_a_rule(p: &Program, e: &Expr) -> bool {
    !direct(p, &[e]).rules.is_empty()
}

/// The first of these statements, when it writes what another one replaces before anything reads it.
fn lost<'p>(acts: &Acts<'p>, stands: &[Stand], stmts: &'p [Stmt]) -> Option<Diag> {
    let p = acts.p;
    let (first, rest) = stmts.split_first()?;
    let (place, value) = match &first.kind {
        StmtKind::Assign { place, value } => (place, Some(value)),
        StmtKind::Mutate { place, .. } => (place, None),
        _ => return None,
    };
    if stands.iter().any(|s| s.reach(p, place) != Reach::None) {
        return None;
    }
    for s in rest {
        let (to, exprs) = match &s.kind {
            StmtKind::Let { value, .. } => (None, vec![value]),
            StmtKind::Assign { place, value } => (Some(place), keys(place).chain([value]).collect()),
            _ => return None,
        };
        if exprs.iter().any(|e| may_read(p, e, &place.root)) {
            return None;
        }
        let Some(to) = to.filter(|to| is_root(&to.root, &place.root)) else { continue };
        let same = to.path.is_empty() || is_same(p, to.span, place.span) && !keys(to).any(|k| calls(p, k));
        if !same {
            return None;
        }
        let what = format!("nothing reads this: `{}` is written again below", p.snippet(place.span));
        let found = Diag::error("E-VACUOUS", first.span, what);
        let pure = value.is_some_and(|v| !keys(place).chain([v]).any(|e| acts.acts(e)));
        return Some(if pure { found.with_edit(first.span, "") } else { found });
    }
    None
}

fn is_root(a: &PlaceRoot, b: &PlaceRoot) -> bool {
    match (a, b) {
        (PlaceRoot::State(a), PlaceRoot::State(b)) => a == b,
        (PlaceRoot::Local { name: a, .. }, PlaceRoot::Local { name: b, .. }) => a == b,
        _ => false,
    }
}

fn keys(place: &Place) -> impl Iterator<Item = &Expr> {
    place.path.iter().filter_map(|step| match step {
        PlaceStep::Index(e) => Some(e),
        PlaceStep::Field(_) => None,
    })
}

/// Whether `e` reads what is at `root`, or runs something that could. A device is written to be seen outside.
fn may_read(p: &Program, e: &Expr, root: &PlaceRoot) -> bool {
    match root {
        PlaceRoot::State(s) => direct(p, &[e]).reads.contains(s) || calls(p, e),
        PlaceRoot::Local { name, .. } => {
            let mut found = false;
            walk_expr(p, e, &mut |x| found |= matches!(&x.kind, ExprKind::Local(n) if n == name));
            found
        }
        PlaceRoot::Device(_) => true,
    }
}

fn calls(p: &Program, e: &Expr) -> bool {
    let does = direct(p, &[e]);
    let mut value = false;
    walk_expr(p, e, &mut |x| {
        value |= matches!(x.kind, ExprKind::CallValue { .. } | ExprKind::Call { callee: Callee::OnType(..), .. });
    });
    value || changes(&does) || !does.fns.is_empty() || !does.rules.is_empty()
}
