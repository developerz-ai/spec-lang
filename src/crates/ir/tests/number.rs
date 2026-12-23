//! Every expression of a program has a number of its own.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

mod support;

use spec_lang_ir::visit::{exprs_of, walk_block, walk_expr};
use spec_lang_ir::{DeclRef, ExprId, HandlerId, NoteId, NoteUse, PretendId};
use std::collections::BTreeSet;

/// The two walks of the crate, the one that numbers and the one that reads, meet the same expressions.
#[test]
fn every_expression_has_a_number_below_the_count_and_no_two_share_one() {
    for p in support::programs() {
        let mut met: Vec<ExprId> = Vec::new();
        // Words are met below, a module's own and a library's alike.
        let is_word = |d: &DeclRef| matches!(d, DeclRef::Handler(_) | DeclRef::Pretend(_) | DeclRef::Note(_));
        let decls = p.modules.iter().flat_map(|m| m.decls.iter().chain(&m.words.decls));
        for d in decls.filter(|d| !is_word(d)) {
            exprs_of(&p, *d).into_iter().for_each(|e| walk_expr(&p, e, &mut |x| met.push(x.id)));
            if let DeclRef::Test(t) = d {
                walk_block(&p, &p.test(*t).body, &mut |x| met.push(x.id));
            }
        }
        p.claims.iter().for_each(|c| walk_expr(&p, &c.expr, &mut |x| met.push(x.id)));
        let ids = |n: usize| 0..u32::try_from(n).unwrap();
        let handlers = ids(p.handlers.len()).map(|i| DeclRef::Handler(HandlerId(i)));
        let pretends = ids(p.pretends.len()).map(|i| DeclRef::Pretend(PretendId(i)));
        let notes = ids(p.notes.len()).map(|i| DeclRef::Note(NoteId(i)));
        for d in handlers.chain(pretends).chain(notes) {
            exprs_of(&p, d).into_iter().for_each(|e| walk_expr(&p, e, &mut |x| met.push(x.id)));
        }
        let members = p.core.members.sigs.values().flat_map(|s| s.params.iter().flatten());
        members.filter_map(|x| x.default.as_ref()).for_each(|e| walk_expr(&p, e, &mut |x| met.push(x.id)));
        // Those that a kind reads are on no declaration.
        let read = p.expansions.iter().flat_map(|x| &x.notes).flat_map(NoteUse::exprs);
        read.for_each(|e| walk_expr(&p, e, &mut |x| met.push(x.id)));
        let numbers: BTreeSet<ExprId> = met.iter().copied().collect();
        assert_eq!(numbers.len(), met.len(), "two expressions have one number");
        assert_eq!(numbers, (0..p.expr_count).map(ExprId).collect(), "a number nobody has, or one past the count");
    }
}
