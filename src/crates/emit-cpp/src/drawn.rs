//! What the checks draw: a property's arguments; for a law, its start world and the arguments of what it calls. A type
//! the runner has no draw for is refused where it is drawn, never drawn in a way of the printer's own.

use spec_lang_diag::Diag;
use spec_lang_ir::TypeId;
use spec_lang_lir::program::CheckWhat;
use spec_lang_lir::{DTy, Info, Lir, Param, TypeDef};
use std::collections::BTreeSet;

/// One refusal for each declaration a check draws a value of such a type for.
pub fn refused(lir: &Lir) -> Vec<Diag> {
    let mut found = Vec::new();
    let mut seen = BTreeSet::new();
    let mut drawn = |info: &Info, types: Vec<&DTy>| {
        let what = types.into_iter().find_map(|t| undrawn(lir, t, &mut BTreeSet::new()));
        if let Some(what) = what.filter(|_| seen.insert(info.qualified.clone())) {
            let refusal = Diag::unsupported(info.span, format!("the C++ printer does not print a generated {what}"));
            found.push(refusal.with_decl(info.qualified.clone()));
        }
    };
    for check in &lir.checks {
        match check.what {
            CheckWhat::Property(t) => {
                let test = lir.test(t);
                drawn(&test.info, checks(&test.params));
            }
            CheckWhat::Law(l) => {
                let law = lir.law(l);
                drawn(&law.info, checks(&law.params));
                let worlds = lir.states.iter().filter(|_| law.trace.is_some());
                worlds.for_each(|s| drawn(&s.info, vec![&s.check]));
                let called = law.traced.iter().chain(&law.start_rules).map(|r| lir.rule(*r));
                called.for_each(|r| drawn(&r.info, checks(&r.params)));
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
fn undrawn(lir: &Lir, t: &DTy, seen: &mut BTreeSet<TypeId>) -> Option<&'static str> {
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
        // A quantity of an Int, whose draw has no unit to give it.
        DTy::Qty(..) => Some("number with a unit"),
        DTy::Between { .. } | DTy::FloatRange { .. } => Some("number of a range"),
        DTy::Len { .. } => Some("value of a given size"),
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
