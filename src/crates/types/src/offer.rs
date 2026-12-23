//! What can stand behind a value: for a reader that completes `x.`.

use crate::Member;
use crate::infer::{NOT_BUILT, arguments, head, signature};
use crate::text::written;
use crate::ty::{Type, erase};
use spec_lang_ir::{CoreHead, CoreSig, DeclRef, Field, OpKind, Program, RuleId, StateId, Ty, TypeDef, TypeId};
use std::collections::BTreeMap;

/// One name behind a dot.
#[derive(Clone, Debug)]
pub struct Offer {
    pub name: String,
    /// What a reader sees behind the name: `: Title`, `(b: Int) -> Int`.
    pub form: String,
    pub member: Member,
}

/// The members of a value of type `t`, by name. A type that is not known has none.
pub fn members_of(p: &Program, t: &Type) -> Vec<Offer> {
    let offer = |name: &str, form: String, member: Member| Offer { name: name.to_string(), form, member };
    let mut out: Vec<Offer> = match t {
        Type::Named(ty, _) => fields(p, *ty).into_iter().chain(declared(p, *ty)).collect(),
        Type::World(m) => {
            let state = |(i, s): (usize, &spec_lang_ir::StateDecl)| {
                let id = StateId(u32::try_from(i).unwrap_or(u32::MAX));
                offer(&s.info.name, colon(p, &s.ty), Member::WorldState(id))
            };
            // The states come first: a member of the one the world stands for does not hide a state of its name.
            let only = p.only_state(*m).map(|s| members_of(p, &erase(p, &p.state(s).ty, &[])));
            let at = offer("at", colon(p, &Ty::Time), Member::Trace);
            p.states.iter().enumerate().map(state).chain(only.into_iter().flatten()).chain([at]).collect()
        }
        Type::Event(rules) => arguments_of(p, rules),
        Type::Step(_) => {
            ["event", "reply", "at", "before", "after"].map(|n| offer(n, String::new(), Member::Trace)).into()
        }
        Type::Trace(_) => [
            ("steps", ""),
            ("states", ""),
            ("eventually", "(p: World -> Bool) -> Bool"),
            ("within", "(d: Time, p: World -> Bool) -> Bool"),
        ]
        .map(|(n, form)| offer(n, form.to_string(), Member::Trace))
        .into(),
        Type::Group(parts) => {
            let part = |(i, (name, t)): (usize, &(String, Type))| {
                offer(name, format!(": {}", t.text(p)), Member::GroupItem(u32::try_from(i).unwrap_or(u32::MAX)))
            };
            parts.iter().enumerate().map(part).collect()
        }
        t => match head(t) {
            Some(head) => core(p, t, head),
            None => Vec::new(),
        },
    };
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out.dedup_by(|a, b| a.name == b.name);
    out
}

fn colon(p: &Program, t: &Ty) -> String {
    format!(": {}", written(p, t))
}

/// The fields of a record, or those of any variant.
fn fields(p: &Program, ty: TypeId) -> Vec<Offer> {
    let one = |f: &Field, member: Member| Offer { name: f.name.to_string(), form: colon(p, &f.ty), member };
    let at = |i: usize| u32::try_from(i).unwrap_or(u32::MAX);
    match &p.ty(ty).def {
        TypeDef::Record(fields) => {
            fields.iter().enumerate().map(|(i, f)| one(f, Member::Field { ty, index: at(i) })).collect()
        }
        TypeDef::Sum(variants) => {
            let mut named: BTreeMap<&str, &Field> = BTreeMap::new();
            for f in variants.iter().flat_map(|v| &v.fields) {
                named.entry(&f.name).or_insert(f);
            }
            let place = |name: &str| {
                let of = |v: &spec_lang_ir::Variant| v.fields.iter().position(|f| f.name == name).map(at);
                variants.iter().map(of).collect()
            };
            named.iter().map(|(name, f)| one(f, Member::VariantField { ty, by_tag: place(name) })).collect()
        }
        TypeDef::Alias(_) | TypeDef::Rules(_) => Vec::new(),
    }
}

/// What the braces of a type declare that is called on a value of it.
fn declared(p: &Program, ty: TypeId) -> Vec<Offer> {
    let on = |t: &Ty| matches!(erase(p, t, &[]), Type::Named(of, _) if of == ty);
    let members = p.members.iter().filter(|((t, _), _)| *t == ty);
    let one = |((_, name), d): (&(TypeId, String), &DeclRef)| {
        let (params, result) = signature(p, *d);
        let (_, others) = params.split_first().filter(|(first, _)| on(&first.ty))?;
        let others: Vec<String> = others.iter().map(|x| format!("{}{}", x.name, colon(p, &x.ty))).collect();
        let result = result.map_or(String::new(), |t| format!(" -> {}", written(p, t)));
        Some(Offer { name: name.clone(), form: format!("({}){result}", others.join(", ")), member: Member::Decl(*d) })
    };
    members.filter_map(one).collect()
}

/// The parameters of the rules an event may be a call of.
fn arguments_of(p: &Program, rules: &[RuleId]) -> Vec<Offer> {
    let at = |i: usize| u32::try_from(i).unwrap_or(u32::MAX);
    let place = |r: &RuleId, name: &str| p.rule(*r).params.iter().position(|x| x.name == name).map(at);
    let params = rules.iter().flat_map(|r| &p.rule(*r).params);
    let one = |x: &spec_lang_ir::Param| Offer {
        name: x.name.to_string(),
        form: colon(p, &x.ty),
        member: Member::EventArg { by_rule: rules.iter().map(|r| (*r, place(r, &x.name))).collect() },
    };
    params.map(one).collect()
}

/// The rows of `libs/core/members.slg` that something computes.
fn core(p: &Program, t: &Type, head: CoreHead) -> Vec<Offer> {
    let of = arguments(t);
    let form = |sig: &CoreSig| {
        let receiver = std::iter::repeat_n("_", of.len());
        let generics: Vec<&str> = receiver.chain(sig.generics.iter().map(|g| g.name.as_str())).collect();
        let text = |t: &Ty| erase(p, t, &of).in_words(p, &generics);
        match &sig.params {
            None => format!(": {}", text(&sig.result)),
            Some(params) => {
                let one = |x: &spec_lang_ir::Param| format!("{}: {}", x.name, text(&x.ty));
                let params = params.iter().map(one).collect::<Vec<_>>().join(", ");
                if sig.kind == OpKind::Rule {
                    format!("({params})")
                } else {
                    format!("({params}) -> {}", text(&sig.result))
                }
            }
        }
    };
    let rows = p.core.members.of(head).filter(|(name, sig)| !sig.on_type && !NOT_BUILT.contains(&(head, name)));
    rows.map(|(name, sig)| Offer { name: name.to_string(), form: form(sig), member: Member::Core(head) }).collect()
}
