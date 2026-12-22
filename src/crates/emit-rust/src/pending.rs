//! What a program may hold that this printer does not print in Rust.
//! A form leaves the list with the code that prints it.

use spec_lang_diag::Diag;
use spec_lang_lir::pending::*;
use spec_lang_lir::{CheckWhat, DTy, Info, Lir, TypeDef};
use std::collections::BTreeSet;

pub const PENDING: &[Form] = &[
    unrounded,
    shifts,
    splits,
    clamps,
    rates,
    draws,
    data,
    casts,
    steps,
    engine,
    liveness,
    conversions,
    passes,
    error_patterns,
    data_field,
    step_time,
    generics,
    places,
    notes,
    labels,
    contracts,
    replays,
    budgets,
    kernel,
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

/// A property, a law or a start world that draws a number, a text or bytes under a name.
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
        DTy::Time
        | DTy::Decimal { .. }
        | DTy::Word(_)
        | DTy::Id(_)
        | DTy::Date
        | DTy::Url
        | DTy::Token
        | DTy::Regex
        | DTy::Float
        | DTy::Bytes
        | DTy::Data
        | DTy::Between { .. }
        | DTy::FloatRange { .. }
        | DTy::Len { .. }
        | DTy::Func(..) => true,
        DTy::Named(t) if seen.insert(t.index()) => match &lir.ty(*t).def {
            TypeDef::Alias { of } => undrawn(lir, of, seen),
            TypeDef::Record { fields } => fields.iter().any(|f| undrawn(lir, &f.check, seen)),
            TypeDef::Sum { variants } => variants.iter().flat_map(|v| &v.fields).any(|f| undrawn(lir, &f.check, seen)),
            TypeDef::RuleSet { .. } | TypeDef::Template => false,
        },
        _ => d.inside().into_iter().any(|x| undrawn(lir, x, seen)),
    }
}
