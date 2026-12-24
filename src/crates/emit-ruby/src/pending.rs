//! What a program may hold that this printer does not print in Ruby.
//! A form leaves the list with the code that prints it.

use spec_lang_diag::Diag;
use spec_lang_lir::node::ExprKind;
use spec_lang_lir::pending::*;
use spec_lang_lir::{Lir, walk};

#[rustfmt::skip] // One name a line, also when they would fit on one: scripts/corpus/pending.test.ts says why.
pub const PENDING: &[Form] = &[
    awaits,
    compared_worlds,
    conversions,
    data,
    data_field,
    devices,
    note_values,
    notes,
    operations,
    passes,
    places,
    replicated,
    run_facts,
    steps_on_behalf,
    views,
];

/// An operation that takes any argument, or that the kernel performs.
fn operations(lir: &Lir) -> Vec<Diag> {
    let mut found = Vec::new();
    walk::program_exprs(lir, &mut |e| {
        let (ExprKind::Effect { handler, op, .. } | ExprKind::EffectRead { handler, op, .. }) = &e.kind else { return };
        let op = &lir.handler(*handler).ops[*op as usize];
        if op.open {
            found.push(Diag::unsupported(e.span, "an operation that takes any argument"));
        } else if op.native.is_some() {
            found.push(Diag::unsupported(e.span, "an operation of the kernel"));
        }
    });
    found
}
