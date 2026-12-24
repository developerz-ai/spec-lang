//! What the checks draw: a property's arguments; for a law, its start world and the arguments of what it calls. A type
//! the runner has no draw for is refused where it is drawn, never drawn in a way of the printer's own.

use crate::family::Family;
use spec_lang_diag::Diag;
use spec_lang_ir::TypeId;
use spec_lang_lir::program::{CheckWhat, StateRole};
use spec_lang_lir::{DTy, Info, Lir, TypeDef};
use std::collections::BTreeSet;

/// What is neither an `Int` nor a `Text`, by what it leans on in a draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Pool {
    Lengths,
    Days,
    Amounts,
    Floats,
    Addresses,
}

impl Pool {
    /// That of the values of a declared type, a number whatever its unit.
    pub fn of(d: &DTy) -> Option<Pool> {
        match d {
            DTy::Time => Some(Pool::Lengths),
            DTy::Date => Some(Pool::Days),
            DTy::Decimal { .. } | DTy::Exact => Some(Pool::Amounts),
            DTy::Float => Some(Pool::Floats),
            DTy::Url => Some(Pool::Addresses),
            DTy::Qty(of, _) | DTy::Between { of, .. } | DTy::FloatRange { of, .. } => Pool::of(of),
            _ => None,
        }
    }

    /// Its member in `Typed`.
    pub fn member(self) -> &'static str {
        match self {
            Pool::Lengths => "lengths",
            Pool::Days => "days",
            Pool::Amounts => "amounts",
            Pool::Floats => "floats",
            Pool::Addresses => "addresses",
        }
    }

    pub fn item(self) -> &'static str {
        match self {
            Pool::Lengths | Pool::Days => "rt::Int",
            Pool::Amounts => "rt::Exact",
            Pool::Floats => "rt::Float",
            Pool::Addresses => "rt::Url",
        }
    }

    pub fn family(self) -> Family {
        match self {
            Pool::Lengths => Family::DrawTime,
            Pool::Days => Family::DrawDate,
            Pool::Amounts => Family::DrawAmount,
            Pool::Floats => Family::DrawFloat,
            Pool::Addresses => Family::DrawUrl,
        }
    }
}

/// Every type a check draws a value of, with the declaration that asks for it.
fn each<'l>(lir: &'l Lir, drawn: &mut dyn FnMut(&'l Info, &'l DTy)) {
    for check in &lir.checks {
        match check.what {
            CheckWhat::Property(t) => {
                let test = lir.test(t);
                test.params.iter().for_each(|p| drawn(&test.info, &p.check));
            }
            CheckWhat::Law(l) => {
                let law = lir.law(l);
                law.params.iter().for_each(|p| drawn(&law.info, &p.check));
                let worlds = lir.states.iter().filter(|s| law.trace.is_some() && s.role == StateRole::Program);
                worlds.for_each(|s| drawn(&s.info, &s.check));
                for r in law.traced.iter().chain(&law.start_rules).map(|r| lir.rule(*r)) {
                    // What somebody owns is taken from its ledger.
                    r.params.iter().filter(|p| p.owned.is_none()).for_each(|p| drawn(&r.info, &p.check));
                }
            }
            CheckWhat::Case { .. } | CheckWhat::Test(_) => {}
        }
    }
}

/// One refusal for each declaration a check draws a value of such a type for.
pub fn refused(lir: &Lir) -> Vec<Diag> {
    let mut found = Vec::new();
    let mut seen = BTreeSet::new();
    each(lir, &mut |info, t| {
        let what = undrawn(lir, t, &mut BTreeSet::new());
        if let Some(what) = what.filter(|_| seen.insert(info.qualified.clone())) {
            let refusal = Diag::unsupported(info.span, format!("the C++ printer does not print a generated {what}"));
            found.push(refusal.with_decl(info.qualified.clone()));
        }
    });
    found
}

/// The pools that the checks draw from.
pub fn pools(lir: &Lir) -> BTreeSet<Pool> {
    let mut pools = BTreeSet::new();
    every(lir, &mut |t| pools.extend(Pool::of(t)));
    pools
}

/// Whether a check draws a text that a pattern leaves.
pub fn walks(lir: &Lir) -> bool {
    let mut any = false;
    every(lir, &mut |t| any |= matches!(t, DTy::Where(_, claim) if lir.claim(*claim).texts.is_some()));
    any
}

/// Every type a check draws a value of, with those inside of it.
fn every(lir: &Lir, found: &mut dyn FnMut(&DTy)) {
    let mut seen = BTreeSet::new();
    each(lir, &mut |_, t| every_in(lir, t, &mut seen, found));
}

fn every_in(lir: &Lir, t: &DTy, seen: &mut BTreeSet<TypeId>, found: &mut dyn FnMut(&DTy)) {
    found(t);
    match t {
        DTy::Named(id) if seen.insert(*id) => match &lir.ty(*id).def {
            TypeDef::Alias { of } => every_in(lir, of, seen, found),
            TypeDef::Record { fields } => fields.iter().for_each(|f| every_in(lir, &f.check, seen, found)),
            TypeDef::Sum { variants } => {
                variants.iter().flat_map(|v| &v.fields).for_each(|f| every_in(lir, &f.check, seen, found));
            }
            TypeDef::RuleSet { .. } | TypeDef::Template => {}
        },
        _ => t.inside().into_iter().for_each(|t| every_in(lir, t, seen, found)),
    }
}

/// What in the type the runner cannot draw.
fn undrawn(lir: &Lir, t: &DTy, seen: &mut BTreeSet<TypeId>) -> Option<&'static str> {
    match t {
        DTy::Regex if lir.patterns.is_empty() => Some("Regex"),
        DTy::Bytes => Some("Bytes"),
        DTy::Data => Some("Data"),
        DTy::Qty(of, _) | DTy::Between { of, .. } | DTy::FloatRange { of, .. } => undrawn(lir, of, seen),
        DTy::Func(..) => Some("function"),
        DTy::Named(id) if seen.insert(*id) => match &lir.ty(*id).def {
            TypeDef::Alias { of } => undrawn(lir, of, seen),
            TypeDef::Record { fields } => fields.iter().find_map(|f| undrawn(lir, &f.check, seen)),
            TypeDef::Sum { variants } => {
                variants.iter().flat_map(|v| &v.fields).find_map(|f| undrawn(lir, &f.check, seen))
            }
            TypeDef::RuleSet { .. } | TypeDef::Template => None,
        },
        _ => t.inside().into_iter().find_map(|t| undrawn(lir, t, seen)),
    }
}
