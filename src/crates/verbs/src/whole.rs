//! Of whole numbers `n >= 6` and `n > 5` say the same, and so do `n <= 5` and `n < 6`: where the type of what is compared
//! has no others, `Int`, its ranges, a fixed width, a `.size`, and the other side is a literal in both. A `Decimal` of 5.5
//! gets in by the one only, and a time has a nanosecond between any two that somebody writes. A constant is not looked at.

use spec_lang_ir::num::{Num, Suffix};
use spec_lang_ir::visit::{exprs_of, walk_block, walk_expr};
use spec_lang_ir::{CmpOp, DeclRef, Expr, ExprKind, UnOp};
use spec_lang_syntax::Span;
use spec_lang_types::{Checked, Type, Typed};

/// The whole number that stands there, itself: `6`, `-6`, `6u8`.
pub(crate) fn literal(e: &Expr) -> Option<i128> {
    match &e.kind {
        ExprKind::Int(n) => Some(*n),
        ExprKind::Num(Num { mant, scale: 0, suffix: Suffix::Word(_) }) => Some(*mant),
        ExprKind::Unary(UnOp::Neg, x) => literal(x)?.checked_neg(),
        _ => None,
    }
}

/// Whether one of the two is a literal, and the other something that is always a whole number.
pub(crate) fn is_whole(typed: &Typed, [a, b]: [&Expr; 2]) -> bool {
    let of = match (literal(a), literal(b)) {
        (None, Some(_)) => a,
        (Some(_), None) => b,
        _ => return false,
    };
    is_always(typed, of)
}

/// Whether it is a whole number, whatever it is.
pub(crate) fn is_always(typed: &Typed, e: &Expr) -> bool {
    matches!(typed.ty(e), Some(Type::Int(_) | Type::Word(_)))
}

/// The same with `>=` and `<=` only: `n > 5` is `n >= 6`.
pub(crate) fn with_itself(op: CmpOp, by: i128) -> Option<(CmpOp, i128)> {
    match op {
        CmpOp::Gt => Some((CmpOp::Ge, by.checked_add(1)?)),
        CmpOp::Lt => Some((CmpOp::Le, by.checked_sub(1)?)),
        CmpOp::Ge | CmpOp::Le => Some((op, by)),
        _ => None,
    }
}

/// Of `n > 5`, `5 < n` and the like: which of the two is the literal, and the comparison as `n` sees it with that number
/// itself.
pub(crate) fn link(typed: &Typed, sides: [&Expr; 2], op: CmpOp) -> Option<(usize, CmpOp, i128)> {
    if !is_whole(typed, sides) {
        return None;
    }
    let (at, op) = if literal(sides[0]).is_some() { (0, turned(op)) } else { (1, op) };
    let (op, by) = with_itself(op, literal(sides[at])?)?;
    Some((at, op, by))
}

/// `5 < n` as `n` sees it: `n > 5`.
pub(crate) fn turned(op: CmpOp) -> CmpOp {
    match op {
        CmpOp::Lt => CmpOp::Gt,
        CmpOp::Le => CmpOp::Ge,
        CmpOp::Gt => CmpOp::Lt,
        CmpOp::Ge => CmpOp::Le,
        op => op,
    }
}

/// What to write in a program for each such comparison, so that two that say the same are one text: the texts in their
/// order. A literal between two others, `x < 5 < y`, is another limit for each of them: it stays as it is written.
pub(crate) fn edits(of: &Checked) -> Vec<(Span, String)> {
    let p = &of.prog;
    let mut out = Vec::new();
    let mut look = |e: &Expr| {
        let ExprKind::Compare(first, rest) = &e.kind else { return };
        let befores = std::iter::once(first.as_ref()).chain(rest.iter().map(|(_, x)| x));
        for (i, (a, (op, b))) in befores.zip(rest).enumerate() {
            let Some((at, now, by)) = link(&of.typed, [a, b], *op) else { continue };
            if (1..rest.len()).contains(&(i + at)) {
                continue;
            }
            let sign = if at == 0 { turned(now) } else { now };
            let sign = if sign == CmpOp::Ge { ">=" } else { "<=" };
            let between = Span { lo: a.span.hi, hi: b.span.lo, ..a.span };
            let Some((before, after)) = p.snippet(between).split_once(['<', '>']) else { continue };
            out.push((between, format!("{before}{sign}{}", after.trim_start_matches('='))));
            // A constant of that value is another text.
            out.push(([a, b][at].span, format!("whole {by}")));
        }
    };
    for d in p.own() {
        exprs_of(p, d).into_iter().for_each(|e| walk_expr(p, e, &mut look));
        if let DeclRef::Test(t) = d {
            walk_block(p, &p.test(t).body, &mut look);
        }
    }
    out.sort_by_key(|(at, _)| (at.file, at.lo));
    out.dedup_by_key(|(at, _)| *at);
    out
}
