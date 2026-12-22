//! When a law breaks from a random lawful world, the world may be one no
//! rule can reach: then the program lacks a state law (card, How it runs 2:
//! "offers the missing law"). This module proposes one.
//!
//! Candidates come from a small catalogue of shapes; one is offered only if
//! it is false on the counterexample's start world and true on every world
//! a sample of reached traces visited. Sampling, not proof: the offer says so.

use crate::scenario::Ctx;
use crate::trace::generate;
use spec_lang_diag::{Diag, Edit};
use spec_lang_engine::{Value, World};
use spec_lang_ir::laws::{called, start_rules, writers};
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use spec_lang_world::{Rng, seed_for};
use std::collections::BTreeSet;

/// Reached traces sampled to test a candidate law.
const SAMPLE: u64 = 40;

/// One candidate: its source and its test on a world.
struct Candidate {
    /// The state it reads.
    state: StateId,
    name: String,
    body: String,
    holds: Box<dyn Fn(&World) -> bool>,
}

/// `w.m.keys.all(k => w.m[k].f == k)` for every map state whose values are
/// records with a field of the key's type.
fn key_fields(prog: &Program) -> Vec<Candidate> {
    let mut out = Vec::new();
    for (i, s) in prog.states.iter().enumerate() {
        let Ty::Map(k, v) = &s.ty else { continue };
        let Ty::Named(t, _) = &**v else { continue };
        let TypeDef::Record(fields) = &prog.ty(*t).def else { continue };
        for (fi, f) in fields.iter().enumerate() {
            if f.ty != **k {
                continue;
            }
            let (m, field) = (s.info.name.clone(), f.name.clone());
            out.push(Candidate {
                state: StateId(u32::try_from(i).unwrap_or(0)),
                name: format!("{m}_under_their_{field}"),
                body: format!("t.states.all(w => w.{m}.keys.all(k => w.{m}[k].{field} == k))"),
                holds: Box::new(move |w: &World| match w.states.get(i) {
                    Some(Value::Map(map)) => map.iter().all(|(key, val)| match val {
                        Value::Record(_, xs) => xs.get(fi) == Some(key),
                        _ => true,
                    }),
                    _ => true,
                }),
            });
        }
    }
    out
}

/// Worlds visited by reached traces of the same rules.
fn reached_worlds(ctx: &Ctx<'_>, law: &LawDecl, traced: &TraceSet) -> Vec<World> {
    let (calls, prefix) = (called(ctx.prog, traced), start_rules(ctx.prog, traced));
    let name = format!("{}#missing", ctx.prog.qualified(&law.info));
    let mut out = Vec::new();
    for i in 0..SAMPLE {
        let mut rng = Rng::new(seed_for(ctx.cfg.seed, &name, i));
        if let Ok(run) = generate(ctx, &mut rng, &calls, &prefix, None, i) {
            out.extend(run.worlds);
        }
    }
    out
}

/// The trace parameter of a law about `state` offered beside `law`: only one that traces every rule that writes the
/// state keeps other laws from starting where it is false. `None` when a rule has no name there.
fn trace_of(prog: &Program, law: &LawDecl, traced: &[RuleId], state: StateId) -> Option<String> {
    let mut rules = traced.to_vec();
    rules.extend(writers(prog, &BTreeSet::from([state])).into_iter().filter(|r| !traced.contains(r)));
    if rules.len() == traced.len() {
        let (i, _) = law.trace()?;
        return Some(prog.snippet(law.params[i].span).to_string());
    }
    let named = |r: &RuleId| {
        let info = &prog.rule(*r).info;
        let bound = prog.module(law.info.module).uses.iter().find_map(|u| match u {
            UseItem::Decl { decl, name, .. } if *decl == DeclRef::Rule(*r) => Some(name.clone()),
            UseItem::Module { module, alias, .. } if *module == info.module => Some(format!("{alias}.{}", info.name)),
            _ => None,
        });
        if info.module == law.info.module { Some(info.name.clone()) } else { bound }
    };
    let names: Option<Vec<String>> = rules.iter().map(named).collect();
    names.map(|names| format!("t: Trace[{}]", names.join(" | ")))
}

/// Add the offer to a lawful-start counterexample: a candidate law that rules
/// the start world out, or the two answers when none fits.
pub(crate) fn offer(ctx: &Ctx<'_>, law: LawId, start: &World, d: Diag) -> Diag {
    let prog = ctx.prog;
    let law = prog.law(law);
    let Some((_, set)) = law.trace() else { return d };
    let worlds = reached_worlds(ctx, law, set);
    let fit = key_fields(prog).into_iter().find(|c| !(c.holds)(start) && worlds.iter().all(|w| (c.holds)(w)));
    let end = Span::new(law.info.span.file, law.info.span.hi, law.info.span.hi);
    let bug = "a rule is wrong: change it so the law holds from this world too";
    match fit {
        Some(c) => {
            let trace = trace_of(prog, law, &set.rules, c.state);
            let edit = trace.map(|trace| Edit {
                span: end,
                text: format!("\n\n@why(\"...\")\nlaw {}({trace}) =\n  {};", c.name, c.body),
            });
            d.with_note(format!(
                "missing law? `{}` is false on this start world and held on all {} worlds of {SAMPLE} reached traces (sampled, not proven)",
                c.body,
                worlds.len()
            ))
            .with_alternative(
                "no rule can reach this world: say so with a state law that traces every rule that writes what it reads",
                edit.into_iter().collect(),
            )
            .with_alternative(bug, Vec::new())
        }
        None => d
            .with_note("no candidate state law from the catalogue excludes this start world")
            .with_alternative(
                "no rule can reach this world: add a law `t.states.all(w => ...)` that excludes it and traces every rule that writes what it reads",
                Vec::new(),
            )
            .with_alternative(bug, Vec::new()),
    }
}
