//! `seen.rs`: every value a world, a call or a constant holds, by the type it stands at. A draw takes one of them again,
//! or a number or a text near one (`rt::draw`).

use crate::code::{Fx, match_stmt, params};
use crate::cx::Cx;
use crate::dty::{Number, repeats};
use crate::expr::int_lit;
use crate::kernel::is_event;
use crate::names::{self, ident};
use spec_lang_emit::model::shown;
use spec_lang_ir::{Mentions, RuleId, StateId};
use spec_lang_lir::node::{Expr, ExprKind};
use spec_lang_lir::pending::UNPRINTED;
use spec_lang_lir::{DTy, LTy, LabelKind, StateRole, TypeDef, set_of};
use std::collections::BTreeSet;

/// The types whose values are kept, each with its field of `Typed`: those that are drawn, and of which a value may be
/// drawn again.
fn kept(cx: &Cx<'_>) -> Vec<(DTy, String)> {
    cx.gens.items.iter().filter(|(d, _)| repeats(cx, d)).cloned().collect()
}

/// Sees the value at `v`, an expression of type `&T`, when there is anything to see in one of `d`.
fn see(cx: &mut Cx<'_>, d: &DTy, v: &str) -> Option<String> {
    let kept = kept(cx);
    if !holds_any(cx, d, &kept, &mut Vec::new()) {
        return None;
    }
    Some(format!("{}({v}, seen);", cx.sees.name(cx.lir, d)))
}

/// The same of a value in a place with these labels: only where they are known.
fn see_in(cx: &mut Cx<'_>, labels: &[LabelKind], d: &DTy, v: &str) -> Option<String> {
    let sees = see(cx, d, v)?;
    match set_of(labels).bits() {
        0 => Some(sees),
        labels => Some(format!("if seen.knows({labels}) {{ {sees} }}")),
    }
}

/// Whether a value of `d` is, or holds, a whole number, a text or one of `kept`.
fn holds_any(cx: &Cx<'_>, d: &DTy, kept: &[(DTy, String)], open: &mut Vec<DTy>) -> bool {
    if kept.iter().any(|(k, _)| k == d) {
        return true;
    }
    if let Some(n) = Number::of(d) {
        return n == Number::Whole || n.is_kept(cx);
    }
    match d {
        DTy::Text => true,
        DTy::Named(t) => {
            // What a type holds through itself, it holds without.
            if open.contains(d) {
                return false;
            }
            open.push(d.clone());
            match &cx.lir.ty(*t).def {
                TypeDef::Alias { of } => holds_any(cx, of, kept, open),
                TypeDef::Record { fields } => fields.iter().any(|f| holds_any(cx, &f.check, kept, open)),
                TypeDef::Sum { variants } => {
                    variants.iter().flat_map(|v| &v.fields).any(|f| holds_any(cx, &f.check, kept, open))
                }
                TypeDef::RuleSet { .. } | TypeDef::Template => false,
            }
        }
        _ => d.inside().into_iter().any(|x| holds_any(cx, x, kept, open)),
    }
}

/// Sees the value at `v`, then what it holds, in order.
fn body(cx: &mut Cx<'_>, d: &DTy) -> String {
    let lir = cx.lir;
    let mut out = Vec::new();
    let copy = cx.copy(&cx.lty(d));
    let own = if copy { "*v" } else { "v.to_owned()" };
    if let Some((_, field)) = kept(cx).iter().find(|(k, _)| k == d) {
        out.push(format!("seen.of.{field}.push({own});"));
    }
    // One on whose kind nothing leans is only kept for its own type.
    let number = Number::of(d).filter(|n| *n == Number::Whole || n.is_kept(cx));
    match d {
        _ if number.is_some() => out.extend(number.map(|n| n.keep(d, "v", true, "seen", cx))),
        DTy::Text => out.push("seen.texts.push(v.to_owned());".into()),
        // What the kernel holds is in nobody's reach.
        DTy::Unit | DTy::Bool | DTy::Trace(_) | DTy::Unchecked(_) => {}
        DTy::Where(x, _) | DTy::Len { of: x, .. } => out.extend(see(cx, x, "v")),
        DTy::Option(x) => {
            out.extend(see(cx, x, "x").map(|s| format!("if let Opt::Some(x) = v {{ {s} }}")));
        }
        DTy::Atomic(x) => out.extend(see(cx, x, "&v.get()")),
        DTy::List(x) | DTy::Array(x, _) | DTy::Set(x) => {
            out.extend(see(cx, x, "x").map(|s| format!("for x in v {{ {s} }}")));
        }
        DTy::Map(k, x) => {
            let (key, value) = (see(cx, k, "k"), see(cx, x, "x"));
            out.extend(match (key, value) {
                (Some(k), Some(x)) => Some(format!("for (k, x) in v {{ {k} {x} }}")),
                (Some(k), None) => Some(format!("for k in v.keys() {{ {k} }}")),
                (None, Some(x)) => Some(format!("for x in v.values() {{ {x} }}")),
                (None, None) => None,
            });
        }
        DTy::Tuple(xs) => {
            for (i, x) in xs.iter().enumerate() {
                out.extend(see(cx, x, &format!("&v.{i}")));
            }
        }
        DTy::Named(t) => match &lir.ty(*t).def {
            TypeDef::Alias { of } => out.extend(see(cx, of, "v")),
            TypeDef::Record { fields } => {
                for (i, f) in (0..).zip(fields) {
                    let at = format!("&{}", crate::dty::read(cx, *t, i, f));
                    out.extend(see_in(cx, &f.labels, &f.check, &at));
                }
            }
            TypeDef::Sum { variants } => {
                let path = cx.type_path(*t, None);
                let mut arms = Vec::new();
                for (tag, var) in (0..).zip(variants) {
                    let (mut names, mut sees) = (Vec::new(), Vec::new());
                    for (i, f) in var.fields.iter().enumerate() {
                        if let Some(s) = see_in(cx, &f.labels, &f.check, &format!("x{i}")) {
                            names.push(format!("{}: x{i}", ident(&f.name)));
                            sees.push(s);
                        }
                    }
                    if !sees.is_empty() {
                        let rest = if names.len() < var.fields.len() { ", .." } else { "" };
                        let name = cx.names.variant(*t, tag);
                        arms.push((format!("{path}::{name} {{ {}{rest} }}", names.join(", ")), sees.join(" ")));
                    }
                }
                out.push(match_stmt("v", &arms, arms.len() < variants.len()));
            }
            TypeDef::RuleSet { .. } | TypeDef::Template => {}
        },
        DTy::Int
        | DTy::Range { .. }
        | DTy::Word(_)
        | DTy::Time
        | DTy::Date
        | DTy::Decimal { .. }
        | DTy::Exact
        | DTy::Float
        | DTy::Qty(..)
        | DTy::Between { .. }
        | DTy::FloatRange { .. }
        | DTy::Id(_)
        | DTy::Bytes
        | DTy::Url
        | DTy::Regex
        | DTy::Token => {}
        DTy::Data | DTy::Func(..) => out.push(UNPRINTED.into()),
    }
    out.join(" ")
}

/// What a world holds, and what the arguments of a call hold: nothing in a program without a law over a trace.
fn places(cx: &mut Cx<'_>) -> [String; 2] {
    let lir = cx.lir;
    let mut world = Vec::new();
    let mut arms = Vec::new();
    if lir.has_traces() {
        for (i, s) in (0..).zip(&lir.states).filter(|(_, s)| s.role == StateRole::Program) {
            let field = cx.names.state(StateId(i)).to_string();
            world.extend(see_in(cx, &s.info.labels, &s.check, &format!("&world.{field}")));
        }
    }
    // What a trace causes leads to a world as well as what it calls.
    let led: BTreeSet<RuleId> = lir.laws.iter().flat_map(|l| l.traced.iter().chain(&l.caused)).copied().collect();
    for id in led {
        let (mut names, mut sees) = (Vec::new(), Vec::new());
        let params = &lir.rule(id).params;
        for (i, (p, name)) in params.iter().zip(names::params(params)).enumerate() {
            if let Some(s) = see_in(cx, &p.labels, &p.check, &format!("x{i}")) {
                names.push(format!("{name}: x{i}"));
                sees.push(s);
            }
        }
        if !sees.is_empty() {
            let rest = if names.len() < params.len() { ", .." } else { "" };
            let event = cx.names.event(id);
            arms.push((format!("Event::{event} {{ {}{rest} }}", names.join(", ")), sees.join(" ")));
        }
    }
    let events = (0..lir.rules.len()).filter(|r| is_event(lir, RuleId(*r as u32)));
    let event = match_stmt("event", &arms, arms.len() < events.count());
    [("world", "World", "a world", world.join(" ")), ("event", "Event", "the arguments of a call", event)].map(
        |(name, ty, says, body)| {
            let list = [format!("{name}: &{ty}"), "seen: &mut Seen<Typed>".into()];
            format!(
                "/// Every value {says} hold{}.\npub fn {name}({}) {{ {body} }}",
                if name == "world" { "s" } else { "" },
                params(&list, &body)
            )
        },
    )
}

/// The `Mentions` of the check `name`; what stands in its constants is seen by a function of this file.
pub fn mentions(m: &Mentions, name: &str) -> String {
    let int = |n: i128| int_lit(n).text;
    let lists: [(&str, Vec<String>); 6] = [
        ("ints", m.ints.iter().map(|n| int(*n)).collect()),
        ("times", m.times.iter().map(|n| int(*n)).collect()),
        ("dates", m.dates.iter().map(|d| int(d.days())).collect()),
        ("urls", m.urls.iter().map(|t| format!("{t:?}")).collect()),
        ("fractions", m.decimals.iter().map(|x| format!("({}, {})", int(x.num()), int(x.den()))).collect()),
        ("texts", m.texts.iter().map(|t| format!("{t:?}")).collect()),
    ];
    let any = lists.iter().filter(|(_, items)| !items.is_empty());
    let mut fields: Vec<String> = any.map(|(name, items)| format!("{name}: &[{}]", items.join(", "))).collect();
    if !m.consts.is_empty() {
        fields.push(format!("consts: crate::seen::{name}"));
    }
    match fields.len() {
        0 => "Mentions::NONE".into(),
        7 => format!("Mentions {{ {} }}", fields.join(", ")),
        _ => format!("Mentions {{ {}, ..Mentions::NONE }}", fields.join(", ")),
    }
}

/// Every value that stands in the constants a check mentions.
fn constants(cx: &mut Cx<'_>, m: &Mentions, name: &str, of: &str) -> Option<String> {
    if m.consts.is_empty() {
        return None;
    }
    let mut lines = Vec::new();
    for (i, id) in m.consts.iter().enumerate() {
        let c = cx.lir.constant(*id);
        let Some(declared) = &c.declared else { continue };
        let Some(sees) = see_in(cx, &c.info.labels, declared, &format!("&c{i}")) else { continue };
        let mut fx = Fx::new(cx, None, true);
        let v = fx.value(&Expr::new(ExprKind::Const(*id), c.ty.clone(), c.info.span));
        lines.extend(v.pre);
        lines.push(format!("let c{i} = {}; {sees}", v.text));
    }
    let body = lines.join(" ");
    let list = params(&["m: &mut Machine".into(), "seen: &mut Seen<Typed>".into()], &body);
    Some(format!("/// Every value the constants of `{of}` hold.\npub fn {name}({list}) -> R<()> {{ {body} Ok(()) }}"))
}

/// The file: what is kept, and one function per type something is seen in.
pub fn file(cx: &mut Cx<'_>) -> String {
    let mut fields: Vec<String> = kept(cx)
        .iter()
        .map(|(d, name)| format!("\n/// `{}`\npub {name}: Vec<{}>,", shown(cx.lir, d), cx.ty(&cx.lty(d), None)))
        .collect();
    let numbers = [
        (Number::Length, "Every length of time, in nanoseconds."),
        (Number::Day, "Every date, in days from 1970-01-01."),
        (Number::Amount(None), "Every decimal and every amount of money."),
        (Number::Float, "Every `Float` with an end."),
    ];
    for (n, says) in numbers.into_iter().filter(|(n, _)| n.is_kept(cx)) {
        if let (list, Some(t)) = n.list() {
            let t = if t == "Int" { t.to_string() } else { cx.runtime_type(t) };
            fields.push(format!("\n/// {says}\npub {list}: Vec<{t}>,"));
        }
    }
    let mut out = vec![format!(
        "/// The values of each type of which one may be drawn again.\n#[derive(Clone, Debug, Default)]\npub struct Typed {{ {} }}",
        fields.join("\n")
    )];
    out.extend(places(cx));
    let lir = cx.lir;
    for (i, l) in lir.laws.iter().enumerate() {
        out.extend(constants(cx, &l.mentions, &format!("law_{i}"), &l.info.qualified));
    }
    for (i, t) in lir.tests.iter().enumerate() {
        out.extend(constants(cx, &t.mentions, &format!("test_{i}"), &t.info.qualified));
    }
    let mut i = 0;
    while i < cx.sees.items.len() {
        let (d, name) = cx.sees.items[i].clone();
        // A slice where Rust would borrow one: `&str`, `&[T]`.
        let t = match &cx.lty(&d) {
            LTy::Text => "str".to_string(),
            LTy::List(x) => format!("[{}]", cx.ty(x, None)),
            other => cx.ty(other, None),
        };
        let body = body(cx, &d);
        out.push(format!(
            "/// A value of `{}`, and what it holds.\nfn {name}(v: &{t}, seen: &mut Seen<Typed>) {{ {body} }}",
            shown(cx.lir, &d)
        ));
        i += 1;
    }
    out.join("\n\n")
}
