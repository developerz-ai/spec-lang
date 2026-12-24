//! What the checks draw: a property's arguments; for a law, its start world and the arguments of what it calls. A type
//! that few programs have is drawn by a file of its own, printed only where a check draws one, or finds one among its
//! constants; a type the runner has no draw for is refused where it is drawn, never drawn in a way of the printer's own.

use crate::plan::Plan;
use spec_lang_diag::Diag;
use spec_lang_ir::TypeId;
use spec_lang_lir::program::{CheckWhat, TypeDef};
use spec_lang_lir::{DTy, Info, Param};
use std::collections::BTreeSet;

/// The draws that lean on other numbers than whole ones, which `Mentions` has to hold for them.
pub const AMOUNTS: &str = "amounts";
pub const FLOATS: &str = "floats";
/// It takes the tables of the types it draws.
pub const PATTERNED: &str = "patterned";
/// It takes the patterns of the program.
pub const AMONG: &str = "among";

/// How the runner draws a type that few programs have.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Rare {
    /// By this one.
    Drawn(Drawing),
    /// Not at all: what it is, for the refusal.
    Undrawn(&'static str),
}

const BYTES: Rare = Rare::Drawn(("draw-bytes.ts", "bytes"));

/// Of the layouts some of whose parts say how large others are, which it is told.
pub const MEASURED: &str = "measured";

/// A file that draws the values of such a type, and the value it is used by.
pub type Drawing = (&'static str, &'static str);

/// Those of what the checks draw, and of the constants they are written with: a draw takes one again, or what it holds.
pub fn drawings(plan: &Plan<'_>) -> BTreeSet<Drawing> {
    let lir = plan.lir;
    let mut found = Vec::new();
    each(plan, |_, types| found.extend(types));
    let mut seen = BTreeSet::new();
    for check in &lir.checks {
        let mentions = match check.what {
            CheckWhat::Property(t) => &lir.test(t).mentions,
            CheckWhat::Law(l) => &lir.law(l).mentions,
            CheckWhat::Case { .. } | CheckWhat::Test(_) => continue,
        };
        let constants = mentions.consts.iter().filter_map(|c| lir.constant(*c).declared.as_ref());
        constants.for_each(|t| rare(plan, t, &mut seen, &mut found));
    }
    let drawn = |r| if let Rare::Drawn(drawing) = r { Some(drawing) } else { None };
    found.into_iter().filter_map(drawn).collect()
}

/// One refusal for each declaration a check draws a value of an undrawn type for.
pub fn refused(plan: &Plan<'_>) -> Vec<Diag> {
    let mut found = Vec::new();
    let mut seen = BTreeSet::new();
    each(plan, |info, types| {
        let what = types.iter().find_map(|r| if let Rare::Undrawn(what) = r { Some(*what) } else { None });
        if let Some(what) = what.filter(|_| seen.insert(info.qualified.clone())) {
            let refusal = format!("TypeScript: a generated {what}");
            found.push(Diag::unsupported(info.span, refusal).with_decl(info.qualified.clone()));
        }
    });
    found
}

/// Every declaration that a check draws values for, with what is rare in their types, in order.
fn each(plan: &Plan<'_>, mut f: impl FnMut(&Info, &[Rare])) {
    let lir = plan.lir;
    let mut drawn = |info: &Info, types: Vec<&DTy>| {
        let mut found = Vec::new();
        let mut seen = BTreeSet::new();
        types.into_iter().for_each(|t| rare(plan, t, &mut seen, &mut found));
        f(info, &found);
    };
    for check in &lir.checks {
        match check.what {
            CheckWhat::Property(t) => drawn(&lir.test(t).info, checks(&lir.test(t).params)),
            CheckWhat::Law(l) => {
                let law = lir.law(l);
                drawn(&law.info, checks(&law.params));
                // Without a trace there is no world to draw.
                if law.trace.is_some() {
                    lir.states.iter().for_each(|s| drawn(&s.info, vec![&s.check]));
                }
                let called = law.traced.iter().chain(&law.start_rules);
                called.map(|r| lir.rule(*r)).for_each(|r| drawn(&r.info, checks(&r.params)));
            }
            CheckWhat::Case { .. } | CheckWhat::Test(_) => {}
        }
    }
}

fn checks(params: &[Param]) -> Vec<&DTy> {
    params.iter().map(|p| &p.check).collect()
}

/// What is rare in the type.
fn rare(plan: &Plan<'_>, t: &DTy, seen: &mut BTreeSet<TypeId>, found: &mut Vec<Rare>) {
    let one = match t {
        DTy::Time => Rare::Drawn(("draw-time.ts", "times")),
        DTy::Date => Rare::Drawn(("draw-date.ts", "dates")),
        DTy::Decimal { .. } | DTy::Exact => Rare::Drawn(("draw-decimal.ts", AMOUNTS)),
        DTy::Float => Rare::Drawn(("draw-float.ts", FLOATS)),
        DTy::Word(_) => Rare::Drawn(("draw-word.ts", "words")),
        DTy::Url => Rare::Drawn(("draw-url.ts", "urls")),
        DTy::Where(base, claim) if plan.lir.claim(*claim).texts.is_some() => {
            // What it is of says where else its values stand.
            rare(plan, base, seen, found);
            Rare::Drawn(("draw-pattern.ts", PATTERNED))
        }
        DTy::Bytes => BYTES,
        DTy::Len { of, .. } if **of == DTy::Bytes => {
            found.push(BYTES);
            Rare::Drawn(("draw-bytes.ts", "sizedBytes"))
        }
        DTy::Len { .. } => Rare::Drawn(("draw-text.ts", "texts")),
        DTy::Between { of, .. } if matches!(**of, DTy::Word(_)) => Rare::Undrawn("range of machine words"),
        DTy::Regex if plan.lir.patterns.is_empty() => Rare::Undrawn("Regex"),
        DTy::Regex => Rare::Drawn(("draw-pattern.ts", AMONG)),
        DTy::Data => Rare::Undrawn("Data"),
        DTy::Func(..) => Rare::Undrawn("function"),
        DTy::Named(id) if seen.insert(*id) => {
            if plan.lir.ty(*id).layout.is_some() {
                found.extend([BYTES, Rare::Drawn(("draw-layout.ts", MEASURED))]);
            }
            let fields: Vec<&DTy> = match &plan.lir.ty(*id).def {
                TypeDef::Alias { of } => vec![of],
                TypeDef::Record { fields } => fields.iter().map(|f| &f.check).collect(),
                TypeDef::Sum { variants } => variants.iter().flat_map(|v| &v.fields).map(|f| &f.check).collect(),
                TypeDef::RuleSet { .. } | TypeDef::Template => Vec::new(),
            };
            return fields.into_iter().for_each(|t| rare(plan, t, seen, found));
        }
        _ => return t.inside().into_iter().for_each(|t| rare(plan, t, seen, found)),
    };
    found.push(one);
}
