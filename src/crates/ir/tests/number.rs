//! Every expression of a program has a number of its own.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

mod support;

use spec_lang_ir::visit::{exprs_of, walk_block, walk_expr};
use spec_lang_ir::{DeclRef, ExprId};
use std::collections::BTreeSet;

/// The two walks of the crate, the one that numbers and the one that reads, meet the same expressions.
#[test]
fn every_expression_has_a_number_below_the_count_and_no_two_share_one() {
    for p in support::programs() {
        let mut met: Vec<ExprId> = Vec::new();
        for d in p.modules.iter().flat_map(|m| &m.decls) {
            exprs_of(&p, *d).into_iter().for_each(|e| walk_expr(&p, e, &mut |x| met.push(x.id)));
            if let DeclRef::Test(t) = d {
                walk_block(&p, &p.test(*t).body, &mut |x| met.push(x.id));
            }
        }
        p.claims.iter().for_each(|c| walk_expr(&p, &c.expr, &mut |x| met.push(x.id)));
        for pretend in &p.pretends {
            let starts = pretend.state.iter().filter_map(|s| s.default.as_ref());
            let arms = pretend.arms.iter().flatten().map(|a| &a.body);
            starts.chain(arms).for_each(|e| walk_expr(&p, e, &mut |x| met.push(x.id)));
        }
        let numbers: BTreeSet<ExprId> = met.iter().copied().collect();
        assert_eq!(numbers.len(), met.len(), "two expressions have one number");
        assert_eq!(numbers, (0..p.expr_count).map(ExprId).collect(), "a number nobody has, or one past the count");
    }
}
