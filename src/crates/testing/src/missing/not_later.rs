//! `until <= w.at + LEASE`: a time that a state holds is never further ahead than a rule may put it. A drawn world has any
//! time there, and a law that says when something is over is false of one that lies years ahead.

use super::Candidate;
use crate::scenario::Ctx;
use spec_lang_engine::{Value, World};
use spec_lang_ir::*;

/// The way from a state to a time in it: a value of the map, a field of the record, and what the variant holds.
struct Way {
    state: StateId,
    of_map: bool,
    field: Option<(usize, String)>,
    /// The tag, the place among its fields, and the pattern that binds the time there.
    variant: Option<(u32, usize, String)>,
}

/// One for each time a state holds: that it has passed, then that it is no further ahead than a constant of the program,
/// the shortest first.
pub(super) fn not_later(ctx: &Ctx<'_>, module: ModuleId) -> Vec<Candidate> {
    let prog = ctx.prog;
    let the_one = prog.only_state(module).map(|s| &prog.state(s).ty);
    if prog.states.iter().any(|s| s.info.name == "at") || the_one.is_some_and(|ty| has_an_at(prog, ty)) {
        return Vec::new();
    }
    let mut lengths: Vec<(i128, String)> = Vec::new();
    if let Ok(mut it) = ctx.interp() {
        for d in prog.own() {
            if let DeclRef::Const(c) = d
                && let Ok(Value::Time(length)) = it.eval_closed(&prog.constant(c).value)
                && let Some(name) = prog.name_in(module, d)
            {
                lengths.push((length, format!(" + {name}")));
            }
        }
    }
    lengths.sort();
    lengths.insert(0, (0, String::new()));
    let ways = (0..).map(StateId).zip(&prog.states).flat_map(|(s, decl)| ways(prog, s, &decl.ty));
    ways.flat_map(|way| {
        lengths.iter().map(move |(length, name)| way.candidate(prog, *length, name)).collect::<Vec<_>>()
    })
    .collect()
}

/// `w.at` may be this field, where the world stands for its one state.
fn has_an_at(prog: &Program, ty: &Ty) -> bool {
    let Ty::Named(t, _) = ty else { return false };
    matches!(&prog.ty(*t).def, TypeDef::Record(fields) if fields.iter().any(|f| f.name == "at"))
}

fn ways(prog: &Program, state: StateId, ty: &Ty) -> Vec<Way> {
    let (of_map, ty) = if let Ty::Map(_, v) = ty { (true, &**v) } else { (false, ty) };
    let mut out = ends(prog, state, of_map, None, ty);
    if let Ty::Named(t, _) = ty
        && let TypeDef::Record(fields) = &prog.ty(*t).def
    {
        for (i, f) in fields.iter().enumerate() {
            out.extend(ends(prog, state, of_map, Some((i, f.name.to_string())), &f.ty));
        }
    }
    out
}

/// The times that a value of `ty` is, or holds in one of its variants.
fn ends(prog: &Program, state: StateId, of_map: bool, field: Option<(usize, String)>, ty: &Ty) -> Vec<Way> {
    let way = |variant| Way { state, of_map, field: field.clone(), variant };
    match ty {
        Ty::Time => vec![way(None)],
        Ty::Option(of) if **of == Ty::Time => vec![way(Some((SOME_TAG, 0, "Some(when)".into())))],
        Ty::Named(t, _) => {
            let TypeDef::Sum(variants) = &prog.ty(*t).def else { return Vec::new() };
            let mut out = Vec::new();
            for (tag, v) in (0..).zip(variants) {
                for (i, f) in v.fields.iter().enumerate().filter(|(_, f)| f.ty == Ty::Time) {
                    out.push(way(Some((tag, i, format!("{}({}: when)", v.name, f.name)))));
                }
            }
            out
        }
        _ => Vec::new(),
    }
}

impl Way {
    fn candidate(&self, prog: &Program, length: i128, ahead: &str) -> Candidate {
        let state = &prog.state(self.state).info.name;
        let of = if self.of_map { "v".to_string() } else { format!("w.{state}") };
        let place = self.field.as_ref().map_or(of.clone(), |(_, name)| format!("{of}.{name}"));
        let each = match &self.variant {
            Some((_, _, pattern)) => format!("{place}.is({pattern}) implies when <= w.at{ahead}"),
            None => format!("{place} <= w.at{ahead}"),
        };
        let all = if self.of_map { format!("w.{state}.values.all(v => {each})") } else { each };
        let named = self.field.as_ref().map_or(String::new(), |(_, name)| format!("_{name}"));
        let Way { state: s, of_map, field, variant } = self;
        let (s, of_map, field, variant) = (*s, *of_map, field.as_ref().map(|(i, _)| *i), variant.clone());
        Candidate {
            state: s,
            name: format!("{state}{named}_is_not_far_ahead"),
            body: format!("t.states.all(w => {all})"),
            holds: Box::new(move |w: &World| {
                let mut held: Vec<&Value> = match w.states.get(s.index()) {
                    Some(Value::Map(m)) if of_map => m.values().collect(),
                    other => other.into_iter().collect(),
                };
                if let Some(i) = field {
                    held.retain_mut(|v| part(v, |held| if let Value::Record(_, xs) = held { xs.get(i) } else { None }));
                }
                if let Some((tag, i, _)) = &variant {
                    held.retain_mut(|v| {
                        part(v, |held| match held {
                            Value::Variant(_, t, xs) if t == tag => xs.get(*i),
                            _ => None,
                        })
                    });
                }
                held.iter().all(|v| !matches!(v, Value::Time(t) if *t > w.now.saturating_add(length)))
            }),
        }
    }
}

/// `v` as the part of it that `of` gives; whether there is one.
fn part<'v>(v: &mut &'v Value, of: impl Fn(&'v Value) -> Option<&'v Value>) -> bool {
    let found = of(v);
    if let Some(found) = found {
        *v = found;
    }
    found.is_some()
}
