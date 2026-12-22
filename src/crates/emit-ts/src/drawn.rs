//! What the checks draw: a property's arguments; for a law, its start world and the arguments of what it calls. A type
//! the runner has no draw for is refused where it is drawn, never drawn in a way of the printer's own.

use crate::plan::Plan;
use spec_lang_diag::Diag;
use spec_lang_ir::TypeId;
use spec_lang_lir::program::{CheckWhat, TypeDef};
use spec_lang_lir::{DTy, Info, Param};
use std::collections::BTreeSet;

/// One refusal for each declaration a check draws a value of such a type for.
pub fn refused(plan: &Plan<'_>) -> Vec<Diag> {
    let lir = plan.lir;
    let mut found = Vec::new();
    let mut seen = BTreeSet::new();
    let mut drawn = |info: &Info, types: Vec<&DTy>| {
        let what = types.into_iter().find_map(|t| undrawn(plan, t, &mut BTreeSet::new()));
        if let Some(what) = what.filter(|_| seen.insert(info.qualified.clone())) {
            let refusal = format!("TypeScript: a generated {what}");
            found.push(Diag::unsupported(info.span, refusal).with_decl(info.qualified.clone()));
        }
    };
    for check in &lir.checks {
        match check.what {
            CheckWhat::Property(t) => drawn(&lir.test(t).info, checks(&lir.test(t).params)),
            CheckWhat::Law(l) => {
                let law = lir.law(l);
                drawn(&law.info, checks(&law.params));
                lir.states.iter().for_each(|s| drawn(&s.info, vec![&s.check]));
                let called = law.traced.iter().chain(&law.start_rules);
                called.map(|r| lir.rule(*r)).for_each(|r| drawn(&r.info, checks(&r.params)));
            }
            CheckWhat::Case { .. } | CheckWhat::Test(_) => {}
        }
    }
    found
}

fn checks(params: &[Param]) -> Vec<&DTy> {
    params.iter().map(|p| &p.check).collect()
}

/// What in the type the runner cannot draw.
fn undrawn(plan: &Plan<'_>, t: &DTy, seen: &mut BTreeSet<TypeId>) -> Option<&'static str> {
    match t {
        DTy::Time => Some("Time"),
        DTy::Decimal { .. } => Some("Decimal"),
        DTy::Word(w) => Some(w.name()),
        DTy::Id(_) => Some("Id"),
        DTy::Date => Some("Date"),
        DTy::Url => Some("Url"),
        DTy::Token => Some("Token"),
        DTy::Regex => Some("Regex"),
        DTy::Float => Some("Float"),
        DTy::Bytes => Some("Bytes"),
        DTy::Data => Some("Data"),
        DTy::Len { .. } => Some("value of a given size"),
        DTy::Func(..) => Some("function"),
        DTy::Named(id) if seen.insert(*id) => match &plan.lir.ty(*id).def {
            TypeDef::Alias { of } => undrawn(plan, of, seen),
            TypeDef::Record { fields } => fields.iter().find_map(|f| undrawn(plan, &f.check, seen)),
            TypeDef::Sum { variants } => {
                variants.iter().flat_map(|v| &v.fields).find_map(|f| undrawn(plan, &f.check, seen))
            }
            TypeDef::RuleSet { .. } | TypeDef::Template => None,
        },
        _ => t.inside().into_iter().find_map(|t| undrawn(plan, t, seen)),
    }
}
