//! Which entries there are: a map keeps those it begins with, and what one state names is there in the other. A drawn
//! world has neither, and `m[k]` of it fails with `Missing`.

use super::Candidate;
use super::way::{Kind, ways};
use crate::scenario::Ctx;
use spec_lang_engine::display::{is_said, show_in};
use spec_lang_engine::{Value, World};
use spec_lang_ir::*;

/// More keys than so many are listed by nobody.
const LISTED: usize = 12;

/// `[Pen, Mug].all(k => k in w.stock)` for every map that has entries from the start.
pub(super) fn from_the_start(ctx: &Ctx<'_>, module: ModuleId, initial: &World) -> Vec<Candidate> {
    let prog = ctx.prog;
    let maps = (0..).map(StateId).zip(&initial.states).filter_map(|(s, v)| match v {
        Value::Map(m) if !m.is_empty() => Some((s, m.keys().cloned().collect::<Vec<_>>())),
        _ => None,
    });
    maps.filter_map(|(s, keys)| {
        let decl = prog.state(s);
        let m = &decl.info.name;
        let labels = prog.labels_of(&decl.info.labels, &decl.ty);
        let all_said = keys.iter().all(|k| is_said(prog, labels, k));
        let keys_text = || keys.iter().map(|k| show_in(prog, labels, k, module)).collect::<Vec<_>>();
        let body = match (in_a_row(&keys), &keys[..]) {
            (Some((first, last)), _) => format!("({first}..={last}).all(k => k in w.{m})"),
            (None, [_]) if all_said => format!("{} in w.{m}", keys_text().concat()),
            (None, _) if all_said && keys.len() <= LISTED => {
                format!("[{}].all(k => k in w.{m})", keys_text().join(", "))
            }
            _ => return None,
        };
        Some(Candidate {
            states: vec![s],
            name: format!("{m}_keeps_its_entries"),
            why: format!("what {m} begins with stays there, whatever becomes of its value"),
            body: format!("t.states.all(w => {body})"),
            holds: Box::new(move |w| {
                let Some(Value::Map(m)) = w.states.get(s.index()) else { return None };
                Some(keys.iter().all(|k| m.contains_key(k)))
            }),
        })
    })
    .collect()
}

/// The first and the last of whole numbers without a gap, where a list of them would be long.
fn in_a_row(keys: &[Value]) -> Option<(i128, i128)> {
    let numbers: Vec<i128> =
        keys.iter().map(|k| if let Value::Int(n) = k { Some(*n) } else { None }).collect::<Option<_>>()?;
    let is_next = |two: &[i128]| two[0].checked_add(1) == Some(two[1]);
    match numbers[..] {
        [first, _, _, .., last] if numbers.windows(2).all(is_next) => Some((first, last)),
        _ => None,
    }
}

/// `w.loans.values.all(v => v.book in w.books)` for every key of one map that another state holds. A plain number or text
/// that happens to be of the same type names nothing.
pub(super) fn of_another(prog: &Program) -> Vec<Candidate> {
    let mut out = Vec::new();
    for (to, target) in (0..).map(StateId).zip(&prog.states) {
        let (Ty::Map(key, _) | Ty::Set(key)) = &target.ty else { continue };
        if !matches!(**key, Ty::Id(_) | Ty::Named(..)) {
            continue;
        }
        let kind = Kind { is: &|ty| *ty == **key, called: "k" };
        for from in (0..).map(StateId).take(prog.states.len()).filter(|from| *from != to) {
            for way in ways(prog, from, &kind, true) {
                let there = &target.info.name;
                let law = way.law(
                    prog,
                    kind.called,
                    |v| format!("{v} in w.{there}"),
                    move |w, v| match w.states.get(to.index()) {
                        Some(Value::Map(m)) => m.contains_key(v),
                        Some(Value::Set(xs)) => xs.contains(v),
                        _ => true,
                    },
                );
                let what = way.name(prog);
                out.push(Candidate {
                    states: vec![from, to],
                    name: format!("{what}_is_in_{there}"),
                    why: format!("what {what} names is there in {there}"),
                    ..law
                });
            }
        }
    }
    out
}
