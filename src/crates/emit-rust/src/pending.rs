//! What a program may hold that this printer does not print in Rust.
//! A form leaves the list with the code that prints it.

use spec_lang_diag::Diag;
use spec_lang_ir::RuleKind;
use spec_lang_lir::node::ExprKind;
use spec_lang_lir::pending::*;
use spec_lang_lir::{CheckWhat, DTy, Given, Info, Lir, TypeDef};
use std::collections::BTreeSet;

#[rustfmt::skip] // One name a line, also when they would fit on one: scripts/corpus/pending.test.ts says why.
pub const PENDING: &[Form] = &[
    conversions,
    data,
    data_field,
    devices,
    draws,
    given_calls_of_rules,
    large_arrays,
    limits,
    liveness,
    note_values,
    notes,
    odd_operations,
    passes,
    places,
    planned_faults,
    replicated,
];

/// A budget that the pass over a run does not watch: `@within` of what is no task, `@alloc`.
fn limits(lir: &Lir) -> Vec<Diag> {
    let fns = lir.fns.iter().map(|f| (&f.info, &f.budget, false));
    let rules = lir.rules.iter().map(|r| (&r.info, &r.budget, r.kind == RuleKind::Task));
    let unwatched = fns.chain(rules).filter(|(_, b, task)| b.no_alloc || b.within.is_some() && !task);
    unwatched.map(|(i, ..)| said(i, "a budget")).collect()
}

fn said(i: &Info, what: &str) -> Diag {
    Diag::unsupported(i.span, format!("this printer does not print {what}")).with_decl(i.qualified.clone())
}

/// `@given(add(1))` of a test or a law, which is no operation of a test, as `clock.at(9h)` is.
fn given_calls_of_rules(lir: &Lir) -> Vec<Diag> {
    let is_call = |g: &Given| matches!(g, Given::Do(e) if !matches!(e.kind, ExprKind::Engine { .. }));
    let all = lir.tests.iter().map(|t| (&t.info, &t.given)).chain(lir.laws.iter().map(|l| (&l.info, &l.given)));
    all.filter(|(_, given)| given.iter().any(is_call)).map(|(i, _)| said(i, "a call in `@given`")).collect()
}

/// An operation that takes any argument, or that the kernel performs.
fn odd_operations(lir: &Lir) -> Vec<Diag> {
    let mut used = Vec::new();
    spec_lang_lir::walk::program_exprs(lir, &mut |e| {
        let (ExprKind::Effect { handler, op, .. } | ExprKind::EffectRead { handler, op, .. }) = &e.kind else { return };
        let op = &lir.handler(*handler).ops[*op as usize];
        if op.open || op.native.is_some() {
            used.push(Diag::unsupported(
                e.span,
                "this printer does not print an operation that a program does not define",
            ));
        }
    });
    used
}

/// A property, a law or a start world that draws bytes, a pattern, data or a function.
fn draws(lir: &Lir) -> Vec<Diag> {
    let mut drawn: Vec<(&Info, &DTy)> = Vec::new();
    let properties = lir.checks.iter().filter_map(|c| if let CheckWhat::Property(t) = c.what { Some(t) } else { None });
    drawn.extend(properties.map(|t| lir.test(t)).flat_map(|t| t.params.iter().map(|p| (&t.info, &p.check))));
    for l in &lir.laws {
        drawn.extend(l.params.iter().map(|p| (&l.info, &p.check)));
        let traced = l.traced.iter().chain(&l.start_rules).map(|r| lir.rule(*r));
        drawn.extend(traced.flat_map(|r| r.params.iter().map(|p| (&r.info, &p.check))));
        drawn.extend(lir.states.iter().map(|s| (&s.info, &s.check)));
    }
    let what = |d: &DTy| undrawn(lir, d, &mut BTreeSet::new());
    let mut said = BTreeSet::new();
    let once = drawn.into_iter().filter(|(i, d)| what(d) && said.insert(&i.qualified));
    let refused = once.map(|(i, _)| {
        Diag::unsupported(i.span, "this printer does not draw values of its types").with_decl(i.qualified.clone())
    });
    refused.collect()
}

/// Whether a value of `d` holds one that `draw.rs` has no generator for.
fn undrawn(lir: &Lir, d: &DTy, seen: &mut BTreeSet<usize>) -> bool {
    match d {
        DTy::Regex | DTy::Bytes | DTy::Data | DTy::Func(..) => true,
        DTy::Named(t) if seen.insert(t.index()) => match &lir.ty(*t).def {
            TypeDef::Alias { of } => undrawn(lir, of, seen),
            TypeDef::Record { fields } => fields.iter().any(|f| undrawn(lir, &f.check, seen)),
            TypeDef::Sum { variants } => variants.iter().flat_map(|v| &v.fields).any(|f| undrawn(lir, &f.check, seen)),
            TypeDef::RuleSet { .. } | TypeDef::Template => false,
        },
        _ => d.inside().into_iter().any(|x| undrawn(lir, x, seen)),
    }
}
