//! The premises of a check that no run of it met: what stands right of such an `implies` was never asked.

use crate::plan::Check;
use spec_lang_engine::watch::{Came, place};
use spec_lang_ir::visit::{exprs_of, walk_block, walk_expr};
use spec_lang_ir::{BinOp, Expr, ExprKind, Program};
use spec_lang_syntax::Span;

/// One `implies` that a check writes: `if_so implies then`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Premise {
    pub(crate) if_so: Span,
    then: Span,
}

/// Every `implies` in the text of a test or a law, in its order. A row of a table has none.
pub(crate) fn premises(p: &Program, check: Check) -> Vec<Premise> {
    let mut found = Vec::new();
    let mut look = |e: &Expr| {
        if let ExprKind::Binary(BinOp::Implies, l, r) = &e.kind {
            found.push(Premise { if_so: l.span, then: r.span });
        }
    };
    match check {
        Check::Row(..) => return found,
        Check::Test(t) | Check::Property(t) => walk_block(p, &p.test(t).body, &mut look),
        Check::Law(_) => {}
    }
    exprs_of(p, check.decl()).into_iter().for_each(|e| walk_expr(p, e, &mut look));
    found.sort_by_key(|q| (q.if_so.lo, q.if_so.hi));
    found.dedup();
    found
}

/// The ones that were never true, by their number. Where one was not met, what stands right of it is not said too.
pub(crate) fn unmet(p: &Program, check: Check, came: &Came) -> Vec<u32> {
    let is_met = |q: &Premise| came.choices.get(&place(q.if_so)).is_some_and(|ways| ways.yes);
    let all = premises(p, check);
    let never: Vec<(u32, Premise)> = (0u32..).zip(all).filter(|(_, q)| !is_met(q)).collect();
    let inside = |a: Span, b: Span| b.file == a.file && b.lo <= a.lo && a.hi <= b.hi;
    let behind = |q: &Premise| never.iter().any(|(_, other)| inside(q.if_so, other.then));
    never.iter().filter(|(_, q)| !behind(q)).map(|(i, _)| *i).collect()
}
