//! The way from a state to the values of one kind that it holds, as a law writes it and as a world has it.

use super::Candidate;
use spec_lang_engine::{Value, World};
use spec_lang_ir::*;

/// What is looked at of a state: all of it, or each key or value of the map it is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Each {
    Whole,
    Key,
    Value,
}

/// A key or a value of the map, a field of the record, what the variant holds, and each item of a list there.
#[derive(Clone)]
pub(super) struct Way {
    pub(super) state: StateId,
    each: Each,
    field: Option<(usize, String)>,
    /// The tag, the place among its fields, and the pattern that binds the value there.
    variant: Option<(u32, usize, String)>,
    is_list: bool,
}

/// What a way leads to: whether a type is that, and what a law calls it where a pattern or a lambda has to.
pub(super) struct Kind<'a> {
    pub(super) is: &'a dyn Fn(&Ty) -> bool,
    pub(super) called: &'static str,
}

/// The ways from `state` to its values of a kind. Its keys are among them where `keys` says so.
pub(super) fn ways(prog: &Program, state: StateId, kind: &Kind<'_>, keys: bool) -> Vec<Way> {
    let from = |each| Way { state, each, field: None, variant: None, is_list: false };
    let mut out = Vec::new();
    let mut all = |from: Way, ty: &Ty| {
        ends(prog, &from, ty, kind, &mut out);
        if let Ty::Named(t, _) = ty
            && let TypeDef::Record(fields) = &prog.ty(*t).def
        {
            for (i, f) in fields.iter().enumerate() {
                ends(prog, &Way { field: Some((i, f.name.to_string())), ..from.clone() }, &f.ty, kind, &mut out);
            }
        }
    };
    match &prog.state(state).ty {
        Ty::Map(k, v) => {
            if keys {
                all(from(Each::Key), k);
            }
            all(from(Each::Value), v);
        }
        ty => all(from(Each::Whole), ty),
    }
    out
}

/// The ways on from a value of `ty`: it is one of the kind, has some as items, or holds one in a variant.
fn ends(prog: &Program, from: &Way, ty: &Ty, kind: &Kind<'_>, out: &mut Vec<Way>) {
    let mut held = |tag, i, pattern| out.push(Way { variant: Some((tag, i, pattern)), ..from.clone() });
    match ty {
        ty if (kind.is)(ty) => out.push(from.clone()),
        Ty::Option(of) if (kind.is)(of) => held(SOME_TAG, 0, format!("Some({})", kind.called)),
        Ty::List(of) | Ty::Set(of) if (kind.is)(of) => out.push(Way { is_list: true, ..from.clone() }),
        Ty::Named(t, _) => {
            let TypeDef::Sum(variants) = &prog.ty(*t).def else { return };
            for (tag, v) in (0..).zip(variants) {
                for (i, f) in v.fields.iter().enumerate().filter(|(_, f)| (kind.is)(&f.ty)) {
                    held(tag, i, format!("{}({}: {})", v.name, f.name, kind.called));
                }
            }
        }
        _ => {}
    }
}

impl Way {
    /// What a law about it is called after: `seats`, `loans_book`.
    pub(super) fn name(&self, prog: &Program) -> String {
        let field = self.field.as_ref().map_or(String::new(), |(_, name)| format!("_{name}"));
        format!("{}{field}", prog.state(self.state).info.name)
    }

    /// The law that says `claim` of each value there: how it is written of one, and whether it is so of one in a world.
    pub(super) fn law(
        &self,
        prog: &Program,
        called: &str,
        claim: impl Fn(&str) -> String,
        holds: impl Fn(&World, &Value) -> bool + 'static,
    ) -> Candidate {
        let state = &prog.state(self.state).info.name;
        let (of, over) = match self.each {
            Each::Whole => (format!("w.{state}"), ""),
            Each::Key => ("key".to_string(), "keys"),
            Each::Value => ("v".to_string(), "values"),
        };
        let place = self.field.as_ref().map_or(of.clone(), |(_, name)| format!("{of}.{name}"));
        let says = match &self.variant {
            Some((_, _, pattern)) => format!("{place}.is({pattern}) implies {}", claim(called)),
            None if self.is_list => format!("{place}.all({called} => {})", claim(called)),
            None => claim(&place),
        };
        let all = if over.is_empty() { says } else { format!("w.{state}.{over}.all({of} => {says})") };
        let way = self.clone();
        Candidate {
            states: vec![self.state],
            name: self.name(prog),
            why: String::new(),
            body: format!("t.states.all(w => {all})"),
            holds: Box::new(move |w| {
                let held = way.held(w);
                (!held.is_empty()).then(|| held.into_iter().all(|v| holds(w, v)))
            }),
        }
    }

    /// The values there in a world.
    fn held<'w>(&self, w: &'w World) -> Vec<&'w Value> {
        let state = w.states.get(self.state.index());
        let mut held: Vec<&Value> = match (state, self.each) {
            (Some(Value::Map(m)), Each::Key) => m.keys().collect(),
            (Some(Value::Map(m)), Each::Value) => m.values().collect(),
            (state, _) => state.into_iter().collect(),
        };
        if let Some((i, _)) = self.field {
            held =
                held.into_iter().filter_map(|v| if let Value::Record(_, xs) = v { xs.get(i) } else { None }).collect();
        }
        if let Some((tag, i, _)) = &self.variant {
            let of = |v: &'w Value| match v {
                Value::Variant(_, t, xs) if t == tag => xs.get(*i),
                _ => None,
            };
            held = held.into_iter().filter_map(of).collect();
        }
        if self.is_list {
            held = held.into_iter().flat_map(items).collect();
        }
        held
    }
}

fn items(v: &Value) -> Vec<&Value> {
    match v {
        Value::List(xs) => xs.iter().collect(),
        Value::Set(xs) => xs.iter().collect(),
        _ => Vec::new(),
    }
}
