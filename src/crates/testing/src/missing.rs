//! When a law breaks from a drawn start, that may be one no rule can reach: then the program lacks a state law (card, How
//! it runs 2: "offers the missing law"). This module says what of the start the program leaves open, and proposes the
//! law.
//!
//! Candidates come from a small catalogue of shapes; one is offered only if it is false on the counterexample's start
//! world and true on every world that a sample of reached traces visited; one that says something of them comes first.
//! Sampling, not proof: the offer says so. Whether the program is well with it only whoever has the project can try.
//!
//! | Shape | Module |
//! |---|---|
//! | a map's records sit under their own key field | here |
//! | a map keeps the entries it begins with; what one state names is there in another | `entries` |
//! | a time that a state holds is no further ahead than a constant | `not_later` |

mod entries;
mod not_later;
mod way;

use crate::scenario::Ctx;
use crate::trace::{Moves, Start, generate};
use spec_lang_diag::{Diag, Edit};
use spec_lang_engine::display::show_state;
use spec_lang_engine::{Value, World};
use spec_lang_ir::laws::writers;
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use spec_lang_world::{Rng, seed_for};
use std::collections::BTreeSet;

/// Reached traces sampled to test a candidate law.
const SAMPLE: u64 = 40;

/// A value that is longer is not said again: it stands in the counterexample, or in the source.
const LONG: usize = 100;

/// Whether a law is so of a world; `None` where the world has nothing that it speaks of.
type Holds = Box<dyn Fn(&World) -> Option<bool>>;

/// One candidate: its source and its test on a world.
struct Candidate {
    /// The states it reads.
    states: Vec<StateId>,
    name: String,
    why: String,
    body: String,
    holds: Holds,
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
            let (m, field) = (s.info.name.clone(), f.name);
            out.push(Candidate {
                states: vec![StateId(u32::try_from(i).unwrap_or(0))],
                name: format!("{m}_under_their_{field}"),
                why: format!("each entry of {m} is kept under its own {field}"),
                body: format!("t.states.all(w => w.{m}.keys.all(k => w.{m}[k].{field} == k))"),
                holds: Box::new(move |w: &World| match w.states.get(i) {
                    Some(Value::Map(map)) if !map.is_empty() => Some(map.iter().all(|(key, val)| match val {
                        Value::Record(_, xs) => xs.get(fi) == Some(key),
                        _ => true,
                    })),
                    _ => None,
                }),
            });
        }
    }
    out
}

/// Worlds visited by reached traces of the same rules.
fn reached_worlds(ctx: &Ctx<'_>, law: &LawDecl, traced: &TraceSet) -> Vec<World> {
    let moves = Moves::of(ctx.prog, traced);
    let name = format!("{}#missing", ctx.prog.qualified(&law.info));
    let mut out = Vec::new();
    for i in 0..SAMPLE {
        let mut rng = Rng::new(seed_for(ctx.cfg.seed, &name, i));
        if let Ok(run) = generate(ctx, &mut rng, &moves, Start::Reached, i, false) {
            out.extend(run.worlds);
        }
    }
    out
}

/// The trace parameter of a law about `states` offered beside `law`: only one that traces every rule that writes them
/// keeps other laws from starting where it is false, and a trace of a state is that. What no rule writes has none: then
/// it is the trace of `law`. `None` when a state has no name there.
fn trace_of(prog: &Program, law: &LawDecl, states: &[StateId]) -> Option<String> {
    let written = states.iter().filter(|s| !writers(prog, &BTreeSet::from([**s])).is_empty());
    let names: Vec<String> =
        written.map(|s| prog.name_in(law.info.module, DeclRef::State(*s))).collect::<Option<_>>()?;
    if names.is_empty() {
        let (i, _) = law.trace()?;
        let (_, traced) = prog.snippet(law.params[i].span).split_once(':')?;
        return Some(format!("t:{traced}"));
    }
    Some(format!("t: Trace[{}]", names.join(" | ")))
}

/// The states that a drawn start has otherwise than the program begins.
fn open(start: &World, initial: &World) -> Vec<StateId> {
    let differ = start.states.iter().zip(&initial.states).map(|(a, b)| a != b);
    (0..).map(StateId).zip(differ).filter(|(_, differs)| *differs).map(|(s, _)| s).collect()
}

/// What a drawn start is, and how the program begins where it differs.
fn drawn(prog: &Program, start: &World, initial: &World, open: &[StateId]) -> String {
    let said = |w: &World, s: StateId| {
        let decl = prog.state(s);
        let v = w.states.get(s.index()).map(|v| show_state(prog, decl, v));
        v.filter(|v| v.chars().count() <= LONG).map(|v| format!("`{} = {v}`", decl.info.name))
    };
    let all = |w: &World| open.iter().map(|s| said(w, *s)).collect::<Option<Vec<_>>>().map(|all| all.join(" with "));
    let is = all(start).unwrap_or_else(|| "it".to_string());
    let begins = all(initial).map(|begins| format!("; it begins with {begins}")).unwrap_or_default();
    format!(
        "this start is drawn, no call led to it: traces start from any world that the types and laws allow, and nothing \
         in the program says that {is} cannot be{begins}"
    )
}

/// Say of a counterexample from a drawn start what the program leaves open there, with the two ways on: a law that rules
/// the start out, the one that is missing where a candidate fits, or that something is wrong. Nothing of a start that is
/// the one the program begins with.
pub(crate) fn offer(ctx: &Ctx<'_>, law: LawId, start: &World, d: Diag) -> Diag {
    let prog = ctx.prog;
    let law = prog.law(law);
    let (Some((_, set)), Ok(it)) = (law.trace(), ctx.interp()) else { return d };
    let (initial, name) = (it.world.clone(), &law.info.name);
    let open = open(start, &initial);
    if open.is_empty() {
        return d;
    }
    let d = d.with_note(drawn(prog, start, &initial, &open));
    let wrong = format!("this start can be: then `{name}` or a rule is wrong about it, and that is to be mended");
    let worlds = reached_worlds(ctx, law, set);
    let candidates = key_fields(prog)
        .into_iter()
        .chain(entries::from_the_start(ctx, law.info.module, &initial))
        .chain(entries::of_another(prog))
        .chain(not_later::not_later(ctx, law.info.module));
    let is_taken = |name: &str| prog.own().any(|d| prog.info(d).name == name);
    // Of how many of the worlds it says something, where it is false of none.
    let held = |c: &Candidate| {
        let said: Vec<bool> = worlds.iter().filter_map(|w| (c.holds)(w)).collect();
        (!said.contains(&false)).then_some(said.len())
    };
    let fits = |c: Candidate| {
        let is_one = (c.holds)(start) == Some(false) && !is_taken(&c.name);
        Some((held(&c).filter(|_| is_one)?, trace_of(prog, law, &c.states)?, c))
    };
    let mut fits: Vec<(usize, String, Candidate)> = candidates.filter_map(fits).collect();
    // One that no world speaks for comes last.
    fits.sort_by_key(|(held, ..)| *held == 0);
    let d = match fits.into_iter().next() {
        Some((held, trace, c)) => {
            let end = Span::new(law.info.span.file, law.info.span.hi, law.info.span.hi);
            let text = format!("\n\n@why(\"{}\")\nlaw {}({trace}) =\n  {};", c.why, c.name, c.body);
            let came = format!("worlds that {SAMPLE} traces from the beginning came to");
            d.with_note(match held {
                0 => format!(
                    "`{}` is false of this start; none of the {} {came} has what it speaks of",
                    c.name,
                    worlds.len()
                ),
                n => format!("`{}` is false of this start and held of all {n} {came} (sampled, not proven)", c.name),
            })
            .with_alternative(
                format!(
                    "this start cannot be: say so with one more law, and no trace starts there; `{name}` stays as it is"
                ),
                vec![Edit { span: end, text }],
            )
        }
        None => {
            let names: Vec<&str> = open.iter().map(|s| prog.state(*s).info.name.as_str()).collect();
            let of = names.iter().map(|s| format!("`w.{s}`")).collect::<Vec<_>>().join(" and ");
            let trace = trace_of(prog, law, &open).unwrap_or_else(|| "t: Trace[..]".to_string());
            d.with_alternative(
                format!(
                    "this start cannot be: say what is always so of {of} in one more law, and no trace starts where it \
                     is not; `{name}` stays as it is. It has the form `law {}_is_well({trace}) = t.states.all(w => ..);`",
                    names.join("_and_")
                ),
                Vec::new(),
            )
        }
    };
    d.with_alternative(wrong, Vec::new()).with_note(format!(
        "`@given(<a test>)` on `{name}` would hide this and mend nothing: no trace has a drawn start then, so the law finds less"
    ))
}
