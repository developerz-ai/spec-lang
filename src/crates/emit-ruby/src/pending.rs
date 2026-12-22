//! What a program may hold that this printer does not print in Ruby.
//! A form leaves the list with the code that prints it.

use spec_lang_diag::Diag;
use spec_lang_ir::{EngineOp, RuleKind};
use spec_lang_lir::node::ExprKind;
use spec_lang_lir::pending::{
    Form, contracts, conversions, data, data_field, devices, error_patterns, functions, generics, given_places,
    installs, labels, liveness, machine_bodies, match_statements, memos, note_values, notes, passes, places,
    range_patterns, replays, replicated, try_calls,
};
use spec_lang_lir::program::Budget;
use spec_lang_lir::{Given, Info, Lir, walk};

pub const PENDING: &[Form] = &[
    data,
    functions,
    try_calls,
    liveness,
    conversions,
    passes,
    match_statements,
    error_patterns,
    range_patterns,
    data_field,
    generics,
    places,
    notes,
    labels,
    contracts,
    replays,
    memos,
    budgets,
    machine_bodies,
    devices,
    replicated,
    given_places,
    given_calls,
    installs,
    laws,
    operations,
    note_values,
];

fn of(info: &Info, what: &str) -> Diag {
    Diag::unsupported(info.span, what).with_decl(&info.qualified)
}

/// `@within` of anything but a task, and `@alloc`: costs that only a target knows.
fn budgets(lir: &Lir) -> Vec<Diag> {
    let costs = |b: &Budget, task: bool| b.no_alloc || b.within.is_some() && !task;
    let fns = lir.fns.iter().filter(|f| costs(&f.budget, false)).map(|f| &f.info);
    let rules = lir.rules.iter().filter(|r| costs(&r.budget, r.kind == RuleKind::Task)).map(|r| &r.info);
    fns.chain(rules).map(|i| of(i, "a budget")).collect()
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

fn laws(lir: &Lir) -> Vec<Diag> {
    lir.laws.iter().filter(|l| l.trace.is_none()).map(|l| of(&l.info, "a law of one world")).collect()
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
