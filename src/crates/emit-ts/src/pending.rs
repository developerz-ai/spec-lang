//! What a program may hold that this printer does not print in TypeScript.
//! A form leaves the list with the code that prints it.

use spec_lang_diag::Diag;
use spec_lang_lir::node::ExprKind;
use spec_lang_lir::pending::{
    Form, contracts, conversions, data, data_field, devices, given_joins, labels, liveness, map_entries, note_values,
    notes, passes, places, replicated,
};
use spec_lang_lir::{Lir, walk};
use spec_lang_syntax::Span;

pub const PENDING: &[Form] = &[
    data,
    liveness,
    conversions,
    passes,
    data_field,
    map_entries,
    places,
    notes,
    labels,
    contracts,
    operations,
    devices,
    replicated,
    given_joins,
    note_values,
];

fn refused(span: Span, what: &str) -> Diag {
    Diag::unsupported(span, format!("this printer does not print {what}"))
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
