//! What a program may hold that this printer does not print in Ruby.
//! A form leaves the list with the code that prints it.

use spec_lang_diag::Diag;
use spec_lang_ir::EngineOp;
use spec_lang_lir::node::ExprKind;
use spec_lang_lir::pending::{
    Form, clamps, contracts, conversions, data, data_field, devices, generics, given_places, installs, labels,
    liveness, note_values, notes, passes, rates, replays, shifts, splits, unrounded,
};
use spec_lang_lir::{Given, Info, Lir, walk};

pub const PENDING: &[Form] = &[
    unrounded,
    shifts,
    splits,
    clamps,
    rates,
    data,
    liveness,
    contracts,
    conversions,
    passes,
    data_field,
    generics,
    notes,
    labels,
    replays,
    devices,
    given_places,
    given_calls,
    installs,
    operations,
    note_values,
];

fn of(info: &Info, what: &str) -> Diag {
    Diag::unsupported(info.span, what).with_decl(&info.qualified)
}

/// A call in `@given`, but for one that sets the clock or the seed.
fn given_calls(lir: &Lir) -> Vec<Diag> {
    let sets = |g: &Given| {
        let Given::Do(call) = g else { return true };
        matches!(call.kind, ExprKind::Engine { op: EngineOp::ClockAt | EngineOp::RandomSeed, .. })
    };
    let tests = lir.tests.iter().filter(|t| !t.given.iter().all(sets));
    tests.map(|t| of(&t.info, "a call in `@given`")).collect()
}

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
