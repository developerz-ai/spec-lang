//! What stands at a hole: its type, and every name that a body there may use, with its type.

use crate::Loaded;
use crate::test::all;
use spec_lang_fill::Hole;
use spec_lang_ir::*;
use spec_lang_types::{Checked, Type, erase, members_of};
use spec_lang_wire::{Json, Object};

/// One name, and what a reader sees behind it: `: Int`, `(n: Int) -> Bool`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    pub name: String,
    pub form: String,
}

/// A hole of a program, and what may stand there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Missing {
    /// `?price`.
    pub hole: String,
    /// What [`super::fill`] takes for it, as short as it means this one alone.
    pub name: String,
    pub decl: String,
    pub at: String,
    pub ty: String,
    pub locals: Vec<Named>,
    /// States, constants and functions of the program that have a name there.
    pub names: Vec<Named>,
    /// What stands behind a dot of a value of a declared type that a local has, by the type.
    pub members: Vec<(String, Vec<Named>)>,
    /// How many checks reach the declaration.
    pub checks: usize,
}

impl Missing {
    pub(super) fn of(loaded: &Loaded<Checked>, hole: &Hole, name: String) -> Missing {
        let p = &loaded.program.prog;
        let info = p.info(hole.decl);
        let home = info.module;
        let text = |t: &Type| t.text(p);
        let typed = |name: &str, t: &Type| Named { name: name.to_string(), form: format!(": {}", text(t)) };
        let names = p.own().filter(|d| *d != hole.decl && !p.is_part(*d));
        let names = names.filter_map(|d| Some(Named { name: p.name_in(home, d)?, form: form(p, d)? })).collect();
        let mut members: Vec<(String, Vec<Named>)> = Vec::new();
        for (_, t) in &hole.locals {
            if matches!(t, Type::Named(..)) && !members.iter().any(|(of, _)| *of == text(t)) {
                let of = members_of(p, t).into_iter().map(|m| Named { name: m.name, form: m.form });
                members.push((text(t), of.collect()));
            }
        }
        let leaning = loaded.index().leaning_on(hole.decl);
        Missing {
            hole: format!("?{}", hole.name),
            name,
            decl: p.qualified(info),
            at: p.location(hole.at).to_string(),
            ty: text(&hole.ty),
            locals: hole.locals.iter().map(|(name, t)| typed(name, t)).collect(),
            names,
            members,
            checks: all(loaded).into_iter().filter(|c| leaning.contains(&c.decl())).count(),
        }
    }

    /// `?price: Int in shop.price  ./shop.slg:3:30`, and below it the names, a line for each kind.
    pub fn text(&self) -> String {
        let listed = |of: &[Named]| of.iter().map(Named::text).collect::<Vec<_>>().join(", ");
        let mut out = format!("{}: {} in {}  {}\n", self.hole, self.ty, self.decl, self.at);
        for (what, of) in [("locals", &self.locals), ("names", &self.names)] {
            if !of.is_empty() {
                out += &format!("  {what:<8} {}\n", listed(of));
            }
        }
        for (ty, of) in self.members.iter().filter(|(_, of)| !of.is_empty()) {
            out += &format!("  {ty:<8} {}\n", listed(of));
        }
        out
    }

    pub fn json(&self) -> Object {
        let listed = |of: &[Named]| of.iter().map(Named::text).collect::<Vec<_>>();
        let members = self.members.iter().filter(|(_, of)| !of.is_empty());
        let members: Object = members.map(|(ty, of)| (ty.as_str(), Json::from(listed(of)))).collect();
        Object::new()
            .set("hole", &self.hole)
            .set("name", &self.name)
            .set("decl", &self.decl)
            .set("at", &self.at)
            .set("type", &self.ty)
            .set("locals", listed(&self.locals))
            .set("names", listed(&self.names))
            .set("members", members)
            .set("checks", self.checks)
    }
}

impl Named {
    fn text(&self) -> String {
        format!("{}{}", self.name, self.form)
    }
}

/// What a declaration is to whoever names it in a body; `None` of one that nobody does.
fn form(p: &Program, d: DeclRef) -> Option<String> {
    let text = |t: &Ty| erase(p, t, &[]).text(p);
    let called = |params: &[Param], result: Option<&Ty>| {
        let params: Vec<String> = params.iter().map(|x| format!("{}: {}", x.name, text(&x.ty))).collect();
        format!("({}){}", params.join(", "), result.map_or(String::new(), |t| format!(" -> {}", text(t))))
    };
    match d {
        DeclRef::Const(c) => p.constant(c).ty.as_ref().map(|t| format!(": {}", text(t))),
        DeclRef::State(s) => Some(format!(": {}", text(&p.state(s).ty))),
        DeclRef::Fn(f) if !p.info(d).name.contains('.') => Some(called(&p.func(f).params, p.func(f).result.as_ref())),
        _ => None,
    }
}
