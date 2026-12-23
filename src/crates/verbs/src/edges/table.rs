//! The rows to paste.

use super::ints::Case;
use super::look::Shown;
use crate::gave::Gave;
use spec_lang_engine::Value;
use spec_lang_engine::display::{is_said, show, show_param, show_state};
use spec_lang_ir::*;
use std::collections::BTreeSet;

/// `today: 31`, and without the name for the first.
fn args(p: &Program, params: &[Param], values: &[Value]) -> String {
    let one = |(i, (x, v)): (usize, (&Param, &Value))| {
        if i == 0 { show_param(p, x, v) } else { format!("{}: {}", x.name, show_param(p, x, v)) }
    };
    params.iter().zip(values).enumerate().map(one).collect::<Vec<_>>().join(", ")
}

fn params_of(p: &Program, d: DeclRef) -> &[Param] {
    match d {
        DeclRef::Fn(f) => &p.func(f).params,
        DeclRef::Rule(r) => &p.rule(r).params,
        _ => &[],
    }
}

/// `refund(1, today: 31)`.
pub(super) fn call(p: &Program, d: DeclRef, values: &[Value]) -> String {
    format!("{}({})", p.info(d).name, args(p, params_of(p, d), values))
}

/// A row; `None` for a call that ended in no reply.
fn row(p: &Program, params: &[Param], reply: LabelSet, s: &Shown) -> Option<String> {
    let gives = match &s.gave {
        Gave::Ok(Value::Unit) => "()".to_string(),
        gave @ (Gave::Ok(_) | Gave::Refused(_)) => gave.text(p, reply),
        _ => return None,
    };
    let asked = args(p, params, &s.case.args);
    Some(if params.len() == 1 { format!("{asked} -> {gives}") } else { format!("({asked}) -> {gives}") })
}

type World<'a> = Vec<(&'a StateDecl, &'a Value)>;

/// The name of a state in the module of `d`.
pub(super) fn state(p: &Program, d: DeclRef, s: &StateDecl) -> String {
    if s.info.module == p.info(d).module { s.info.name.clone() } else { p.qualified(&s.info) }
}

/// What can be pasted, and what of the calls cannot.
pub(super) struct Table {
    /// The rows of a `fn` that it does not have; for a rule a test for each world it was called in.
    pub(super) texts: Vec<String>,
    /// The states of other modules that some of the calls need: a `@given` sets those of its own module and no others.
    pub(super) out_of_reach: Vec<String>,
    /// The calls with a value that is not shown: a row with a hole in it is no example.
    pub(super) hidden: usize,
}

/// The table of `d`, whose reply has the labels `reply`.
pub(super) fn of<'a>(
    p: &'a Program,
    d: DeclRef,
    params: &[Param],
    reply: LabelSet,
    rows: &[&'a Shown],
    world: &dyn Fn(&'a Case) -> World<'a>,
) -> Table {
    let mut worlds: Vec<(World<'a>, Option<String>, Vec<String>)> = Vec::new();
    let (mut out_of_reach, mut hidden) = (BTreeSet::new(), 0);
    let is_all_said = |s: &Shown, w: &World<'_>| {
        let args = params.iter().zip(&s.case.args).all(|(x, v)| is_said(p, p.labels_of(&x.labels, &x.ty), v));
        let states = w.iter().all(|(s, v)| is_said(p, p.labels_of(&s.info.labels, &s.ty), v));
        args && states && s.gave.is_said(p, reply)
    };
    for s in rows {
        let Some(row) = row(p, params, reply, s) else { continue };
        let w = world(&s.case);
        let others: Vec<String> =
            w.iter().filter(|(s, _)| s.info.module != p.info(d).module).map(|(s, _)| p.qualified(&s.info)).collect();
        if !others.is_empty() {
            out_of_reach.extend(others);
            continue;
        }
        if !is_all_said(s, &w) {
            hidden += 1;
            continue;
        }
        let same =
            |x: &World<'_>| x.iter().map(|(s, v)| (&s.info.name, v)).eq(w.iter().map(|(s, v)| (&s.info.name, v)));
        let now = s.case.now.as_ref().filter(|now| **now != Value::Time(0));
        let now = now.map(|now| format!("clock.at({})", show(p, now)));
        let i = worlds.iter().position(|(x, at, _)| same(x) && *at == now).unwrap_or(worlds.len());
        if i == worlds.len() {
            worlds.push((w, now, Vec::new()));
        }
        if !worlds[i].2.contains(&row) {
            worlds[i].2.push(row);
        }
    }
    let name = &p.info(d).name;
    // `Bits.has` is no name for a test.
    let test = name.replace('.', "_").to_lowercase();
    let test = if name.contains('.') { &test } else { name };
    let note =
        |rows: &[String]| format!("@cases(\n{})\n", rows.iter().map(|r| format!("  {r},\n")).collect::<String>());
    let mut out = Vec::new();
    for (i, (world, now, rows)) in worlds.iter().enumerate() {
        if let (DeclRef::Fn(f), true) = (d, world.is_empty()) {
            let is_there = |r: &&String| {
                let plain = |text: &str| text.split_whitespace().collect::<String>();
                !p.func(f).cases.iter().any(|c| plain(p.snippet(c.span)) == plain(r))
            };
            let new: Vec<String> = rows.iter().filter(is_there).cloned().collect();
            if !new.is_empty() {
                out.push(note(&new));
            }
            continue;
        }
        let states = world.iter().map(|(s, v)| format!("{} -> {}", s.info.name, show_state(p, s, v)));
        let given: Vec<String> = now.iter().cloned().chain(states).collect();
        let mut text = if given.is_empty() { String::new() } else { format!("@given({})\n", given.join(", ")) };
        let result = match d {
            DeclRef::Fn(f) => p.func(f).result.as_ref(),
            DeclRef::Rule(r) => p.rule(r).result.as_ref(),
            _ => None,
        };
        let result = result.filter(|ty| !matches!(ty, Ty::Unit));
        let number = if i == 0 { String::new() } else { format!("_{}", i + 1) };
        if params.is_empty() {
            // A row has an argument.
            let steps: String = rows.iter().map(|r| format!("  {name}{r};\n")).collect();
            out.push(format!("{text}test {test}_at_its_edges{number} = {{\n{steps}}}\n"));
            continue;
        }
        text += &note(rows);
        let taken: Vec<&str> = params.iter().map(|x| p.snippet(x.span)).collect();
        let passed = params
            .iter()
            .enumerate()
            .map(|(i, x)| if i == 0 { x.name.to_string() } else { format!("{0}: {0}", x.name) });
        let call = format!("{name}({})", passed.collect::<Vec<_>>().join(", "));
        let (gives, body) = match result {
            Some(ty) => (format!(" -> {}", spec_lang_engine::display::show_ty(p, ty)), format!("return {call};")),
            None => (String::new(), format!("{call};")),
        };
        out.push(format!("{text}test {test}_at_its_edges{number}({}){gives} = {{\n  {body}\n}}\n", taken.join(", ")));
    }
    Table { texts: out, out_of_reach: out_of_reach.into_iter().collect(), hidden }
}
