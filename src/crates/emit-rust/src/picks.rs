//! What a filter picks out and nobody keeps: such a list holds references to the items, `Vec<&Row>`, and copies none.

use crate::code::Fx;
use crate::cx::given_anew;
use crate::names::ident;
use spec_lang_lir::node::{Expr, ExprKind, Stmt, StmtKind};
use spec_lang_lir::{LTy, Prim, walk};

/// Whether the primitive only looks at the items of its first argument, each by itself: with its function it is lent one,
/// and copies what it gives back.
pub fn looks(op: Prim) -> bool {
    matches!(
        op,
        Prim::ListFilter
            | Prim::ListMap
            | Prim::ListFlatMap
            | Prim::ListFold
            | Prim::ListAll
            | Prim::ListAny
            | Prim::ListFind
            | Prim::ListPosition
            | Prim::ListMinBy
            | Prim::ListMaxBy
    )
}

pub fn is_filter(e: &Expr) -> bool {
    matches!(e.kind, ExprKind::Prim { op: Prim::ListFilter, .. })
}

/// The primitive with its list and its function, where that is written in place: only then its type is known, and which
/// of `&Row` and `&&Row` it is lent.
pub fn looked_at(e: &Expr) -> Option<&Expr> {
    match &e.kind {
        ExprKind::Prim { op: Prim::ListSize, args, .. } => args.first(),
        ExprKind::Prim { op, args, .. } if looks(*op) => {
            let is_inline = args.last().is_some_and(|f| matches!(f.kind, ExprKind::Lambda(_)));
            args.first().filter(|_| is_inline)
        }
        _ => None,
    }
}

/// The local that the value is, or is a part of.
fn root(e: &Expr) -> Option<(&Expr, &str)> {
    match &e.kind {
        ExprKind::Local(n) => Some((e, n)),
        ExprKind::Field { recv, .. } => root(recv),
        _ => None,
    }
}

impl Fx<'_, '_> {
    /// Whether `value`, which `name` holds in `rest`, may be references: a filter over a part of a local that stays as it
    /// is, in a list that `rest` only looks at.
    pub fn is_picked(&self, name: &str, value: &Expr, rest: &[Stmt]) -> bool {
        // A list of numbers is as good itself.
        let is_large = matches!(&value.ty, LTy::List(item) if !self.cx.copy(item));
        let Some((_, from)) = looked_at(value).and_then(root) else { return false };
        let is_changed = |n: &str| given_anew(rest).contains(n);
        is_filter(value)
            && is_large
            && !is_changed(name)
            && !is_changed(from)
            && (self.lent.contains_key(&ident(from)) || !self.leaves(from, rest))
            && is_looked_at(name, rest)
    }

    /// Whether some read in `rest` gives the local's value away.
    fn leaves(&self, name: &str, rest: &[Stmt]) -> bool {
        let mut found = false;
        rest.iter().for_each(|s| {
            walk::stmt_exprs(s, &mut |e| {
                found |= matches!(&e.kind, ExprKind::Local(n) if n == name) && self.cx.moves.takes(e);
            });
        });
        found
    }

    /// Whether the local holds references to the items of its list.
    pub fn holds_picks(&self, e: &Expr) -> bool {
        matches!(&e.kind, ExprKind::Local(n) if self.picks.contains(&ident(n)))
    }
}

/// Whether every read of the local is by one who only looks at the items.
fn is_looked_at(name: &str, rest: &[Stmt]) -> bool {
    let is_it = |e: &Expr| matches!(&e.kind, ExprKind::Local(n) if n == name);
    let (mut reads, mut looks, mut is_caught) = (0, 0, false);
    for s in rest {
        walk::stmt_exprs(s, &mut |e| {
            reads += usize::from(is_it(e));
            looks += usize::from(looked_at(e).is_some_and(is_it));
            is_caught |= matches!(&e.kind, ExprKind::Lambda(l) if l.captures.iter().any(|(n, _)| n == name));
        });
    }
    walk::stmts(rest, &mut |s| looks += usize::from(matches!(&s.kind, StmtKind::For { iter, .. } if is_it(iter))));
    reads == looks && !is_caught
}
