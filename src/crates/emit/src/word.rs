//! What whoever wrote a wrong word at a shell is told of the type that it had to be of: `Price, such as 2.50EUR`.

use crate::model::shown;
use spec_lang_ir::LabelSet;
use spec_lang_lir::eval::Machine;
use spec_lang_lir::eval::show::interpolate;
use spec_lang_lir::eval::value::Value;
use spec_lang_lir::{DTy, Lir, TypeDef};
use std::rc::Rc;

/// How many variants of a sum are named.
const NAMED: usize = 5;

/// The type by its name, and what one looks like: `Person: ana, bo`, `Amount: 1 to 20`, `Price, such as 2.50EUR`. Of a type
/// of texts, and of one whose claim refuses all that is tried here, the name alone.
pub(crate) fn wanted(lir: &Lir, d: &DTy) -> String {
    let name = name(lir, d);
    let (base, is_claimed) = under(lir, d, false);
    let is_right = |v: &Value<'_>| {
        // A claim that stops says no.
        matches!(Machine::nowhere(lir).conform(v, d, LabelSet::default()), Ok(None))
    };
    match base {
        DTy::Named(t) => {
            let TypeDef::Sum { variants } = &lir.ty(*t).def else { return name };
            let of = lir.values_of(*t);
            let right = (0..).zip(variants).filter(|(i, _)| is_right(&Value::Variant(of, *i, Rc::default())));
            let is_alone = |low: &str| variants.iter().filter(|v| v.name.to_lowercase() == low).count() == 1;
            let word =
                |name: &str| Some(name.to_lowercase()).filter(|low| is_alone(low)).unwrap_or_else(|| name.into());
            listed(&name, &right.map(|(_, v)| word(&v.name)).collect::<Vec<_>>())
        }
        DTy::Bool => {
            let right = [true, false].into_iter().filter(|b| is_right(&Value::Bool(*b)));
            listed(&name, &right.map(|b| b.to_string()).collect::<Vec<_>>())
        }
        DTy::Range { lo, hi, inclusive } if !is_claimed => {
            format!("{name}: {lo} to {}", if *inclusive { *hi } else { hi - 1 })
        }
        DTy::Word(w) if !is_claimed => format!("{name}: {} to {}", (*w).min(), (*w).max()),
        _ => match candidates(base).into_iter().find(is_right) {
            // A program shows one as `Id(7)`, and whoever writes one its number.
            Some(Value::Id(n)) => format!("{name}, such as {n}"),
            Some(v) => format!("{name}, such as {}", interpolate(lir, &v)),
            None => name,
        },
    }
}

fn listed(name: &str, words: &[String]) -> String {
    let more = words.len().saturating_sub(NAMED);
    let first = words[..words.len() - more].join(", ");
    match (words.len(), more) {
        (0, _) => name.to_string(),
        (_, 0) => format!("{name}: {first}"),
        _ => format!("{name}: {first} and {more} more"),
    }
}

/// The type's own name, without its claim: `Price`, `Int`, `Text[1..=40]`.
fn name(lir: &Lir, d: &DTy) -> String {
    match d {
        DTy::Named(t) => lir.ty(*t).info.name.clone(),
        DTy::Where(base, _) => name(lir, base),
        DTy::Range { .. } => "Int".into(),
        _ => shown(lir, d),
    }
}

/// The type under its names, sizes and claims, and whether there is a claim.
fn under<'l>(lir: &'l Lir, d: &'l DTy, is_claimed: bool) -> (&'l DTy, bool) {
    match d {
        DTy::Named(t) => match &lir.ty(*t).def {
            TypeDef::Alias { of } => under(lir, of, is_claimed),
            _ => (d, is_claimed),
        },
        DTy::Where(base, _) => under(lir, base, true),
        DTy::Len { of, .. } => under(lir, of, is_claimed),
        _ => (d, is_claimed),
    }
}

/// Some values of a type, the likeliest first. A text can be anything, and one of ours would say nothing.
fn candidates(base: &DTy) -> Vec<Value<'static>> {
    const WHOLE: [i128; 9] = [7, 1, 0, 10, 100, 1000, 10_000, 1_000_000, -1];
    const HUNDREDTHS: [i128; 8] = [250, 2000, 25, 1, 0, 10_000, 1_000_000, -250];
    const SECOND: i128 = 1_000_000_000;
    match base {
        DTy::Int => WHOLE.map(Value::Int).to_vec(),
        DTy::Range { lo, hi, .. } => WHOLE.into_iter().chain([*lo, *hi]).map(Value::Int).collect(),
        DTy::Word(w) => {
            WHOLE.into_iter().filter(|n| *n >= (*w).min() && *n <= (*w).max()).map(|n| Value::Word(*w, n)).collect()
        }
        DTy::Id(_) => WHOLE.map(Value::Id).to_vec(),
        DTy::Time => {
            [90 * SECOND, SECOND, 3600 * SECOND, 86_400 * SECOND, SECOND / 1000, 0, -SECOND].map(Value::Time).to_vec()
        }
        // 2026-12-23, and the first day of 2000, 1970 and 2100.
        DTy::Date => [20_810, 10_957, 0, 47_482].map(Value::Date).to_vec(),
        DTy::Url => vec![Value::Url("https://a.example/".into())],
        DTy::Decimal { scale } => HUNDREDTHS.into_iter().filter_map(|n| decimal(n, *scale)).collect(),
        DTy::Qty(of, unit) => {
            let unit = Rc::new(unit.clone());
            candidates(of).into_iter().map(|n| Value::Qty(Rc::new(n), unit.clone())).collect()
        }
        _ => Vec::new(),
    }
}

/// So many hundredths with `scale` digits after the point, where they have no more.
fn decimal(hundredths: i128, scale: u32) -> Option<Value<'static>> {
    let units = hundredths.checked_mul(10_i128.checked_pow(scale)?)?;
    (units % 100 == 0).then_some(Value::Decimal(units / 100, scale))
}
