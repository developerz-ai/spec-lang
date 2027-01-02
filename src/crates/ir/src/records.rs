//! What a pretend writes down for the test alone. The state of a pretend goes on where a test starts from another, as
//! what a test told it does; a record begins anew, so a test reads in `out.text` what it has said itself.

use crate::visit::{walk_expr, walk_stmts_in_expr};
use crate::*;
use std::collections::BTreeSet;

/// Of each state of a pretend whether it is a record: only operations of a test read it, none of them changes it, and
/// what the calls of a program do to it goes well whatever it holds. So no program can tell that it began anew.
pub(crate) fn records(p: &Program, pretend: &Pretend) -> Vec<bool> {
    let arms =
        || p.handler(pretend.handler).ops.iter().zip(&pretend.arms).filter_map(|(op, arm)| Some((op, arm.as_ref()?)));
    let is_record = |s: &Param| {
        let alone = arms().all(|(op, arm)| match op.kind {
            OpKind::Test => !changed(p, &arm.body).contains(&s.name),
            _ => !named(p, &arm.body).contains(&s.name) && always_goes_well(p, s, &arm.body),
        });
        let begins = s.default.as_ref().map(|d| named(p, d)).unwrap_or_default();
        alone && pretend.state.iter().all(|other| !begins.contains(&other.name))
    };
    pretend.state.iter().map(is_record).collect()
}

/// The names that an expression reads, those of the places it changes left out.
pub(crate) fn named(p: &Program, e: &Expr) -> BTreeSet<Name> {
    let mut out = BTreeSet::new();
    walk_expr(p, e, &mut |x| {
        if let ExprKind::Local(name) = &x.kind {
            out.insert(*name);
        }
    });
    out
}

/// The names of what it changes.
pub(crate) fn changed(p: &Program, e: &Expr) -> BTreeSet<Name> {
    let mut out = BTreeSet::new();
    walk_stmts_in_expr(p, e, &mut |s| out.extend(changes(s).map(|(name, _)| name)));
    out
}

/// The local that a statement changes, and the way to the place in it.
fn changes(s: &Stmt) -> Option<(Name, &[PlaceStep])> {
    let (StmtKind::Assign { place, .. } | StmtKind::Mutate { place, .. } | StmtKind::MemberCall { place, .. }) =
        &s.kind
    else {
        return None;
    };
    let PlaceRoot::Local { name, .. } = &place.root else { return None };
    Some((*name, &place.path))
}

/// Whether every change of `s` in `e` is one that cannot be refused for what `s` holds: a list or a set gets one more, a
/// map an entry, or all of it is written anew.
fn always_goes_well(p: &Program, s: &Param, e: &Expr) -> bool {
    let (ty, claims) = open(p, &s.ty);
    let mut well = true;
    walk_stmts_in_expr(p, e, &mut |x| {
        let Some((_, path)) = changes(x).filter(|(name, _)| *name == s.name) else { return };
        well &= claims.is_empty()
            && match (&x.kind, &*ty, path) {
                (StmtKind::Assign { .. }, _, [])
                | (StmtKind::Assign { .. }, Ty::Map(..), [PlaceStep::Index(_)])
                | (StmtKind::Mutate { op: MutOp::Push, .. }, Ty::List(_), [])
                | (StmtKind::Mutate { op: MutOp::Insert, .. }, Ty::Set(_), []) => true,
                (StmtKind::Mutate { op: MutOp::Insert, args, .. }, Ty::List(_), []) => {
                    args.first().is_some_and(|at| matches!(&at.kind, ExprKind::Num(n) if n.whole() == Ok(0)))
                }
                _ => false,
            };
    });
    well
}
