//! Which edits could make a run another one. One in a place that no run came to does not, nor `<=` for `<` where no
//! two values were ever equal: that needs no run to know.

use spec_lang_ir::visit::{walk_expr, walk_stmts_in_expr};
use spec_lang_ir::{DeclRef, ExprKind, Program, StmtKind};
use spec_lang_mutate::{Mutant, Op};
use spec_lang_syntax::Span;
use spec_lang_testing::{Came, Ways, place};

/// Whether `m` could change a run that came to `came`.
pub(super) fn could_change(p: &Program, came: &Came, m: &Mutant) -> bool {
    came_to(p, came, m) && (m.op != Op::Edge || stood_on_the_edge(p, came, m))
}

fn came_to(p: &Program, came: &Came, m: &Mutant) -> bool {
    let body = match m.decl {
        DeclRef::Fn(f) => p.func(f).body.expr(),
        DeclRef::Rule(r) => p.rule(r).body.expr(),
        _ => None,
    };
    let Some(body) = body else { return true };
    let ways = |at: Span| came.choices.get(&place(at)).copied().unwrap_or_default();
    let holds = |at: Span| at.file == m.span.file && at.lo <= m.span.lo && m.span.hi <= at.hi;
    let mut asked = true;
    // Behind a choice: where it stands, which way leads there, and what is there.
    let mut behind = |at: Span, went: fn(Ways) -> bool, there: Span| asked &= !holds(there) || went(ways(at));
    walk_expr(p, body, &mut |e| match &e.kind {
        ExprKind::Match { arms, .. } => arms.iter().for_each(|a| behind(a.span, |w| w.yes, a.value.span)),
        ExprKind::If { cond, then, els } => {
            behind(cond.span, |w| w.yes, then.span);
            behind(cond.span, |w| w.no, els.span);
        }
        _ => {}
    });
    walk_stmts_in_expr(p, body, &mut |s| match &s.kind {
        StmtKind::If { cond, then, els } => {
            behind(cond.span, |w| w.yes, then.span);
            els.iter().for_each(|els| behind(cond.span, |w| w.no, els.span));
        }
        StmtKind::While { cond, body } => behind(cond.span, |w| w.yes, body.span),
        StmtKind::Match { arms, .. } => arms.iter().for_each(|a| behind(a.span, |w| w.yes, a.body.span)),
        _ => {}
    });
    asked
}

/// Whether two equal numbers were ever compared by the sign that `m` changes. What is known are comparisons of `Int`s;
/// of another one the answer is that it could be.
fn stood_on_the_edge(p: &Program, came: &Came, m: &Mutant) -> bool {
    // A comparison is the place of its right operand, which is the next thing after the sign.
    let next = came.edges.range((m.span.file.0, m.span.hi, 0)..).next();
    let is_next =
        |lo: u32| p.snippet(Span { lo: m.span.hi, hi: lo, ..m.span }).chars().all(|c| c.is_whitespace() || c == '(');
    match next.filter(|((file, lo, _), _)| *file == m.span.file.0 && is_next(*lo)) {
        Some((_, edge)) => edge.holds == Some(0) || edge.fails == Some(0),
        None => true,
    }
}
