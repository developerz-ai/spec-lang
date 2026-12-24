//! What a program may hold that this printer does not print in TypeScript.
//! A form leaves the list with the code that prints it.

use spec_lang_diag::Diag;
use spec_lang_lir::node::ExprKind;
use spec_lang_lir::pending::*;
use spec_lang_lir::program::StateRole;
use spec_lang_lir::{Lir, walk};
use spec_lang_syntax::Span;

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

fn refused(span: Span, what: &str) -> Diag {
    Diag::unsupported(span, format!("this printer does not print {what}"))
}

/// `@mmio`.
fn devices(lir: &Lir) -> Vec<Diag> {
    let of = lir.states.iter().filter(|s| s.role == StateRole::Device);
    of.map(|s| refused(s.info.span, "a device").with_decl(&s.info.qualified)).collect()
}

/// An operation that takes any argument, or that the kernel performs.
fn operations(lir: &Lir) -> Vec<Diag> {
    let mut found = Vec::new();
    walk::program_exprs(lir, &mut |e| {
        let (ExprKind::Effect { handler, op, .. } | ExprKind::EffectRead { handler, op, .. }) = &e.kind else { return };
        let op = &lir.handler(*handler).ops[*op as usize];
        if op.open || op.native.is_some() {
            found.push(refused(e.span, "an operation of this kind"));
        }
    });
    found
}
