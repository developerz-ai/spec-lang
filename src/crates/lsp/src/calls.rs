//! Who calls a `fn`, a rule or a task, and what it calls. A test, a law and an app call too, and so does whoever emits
//! an event that something waits for.

use crate::navigate::{Word, location};
use crate::outline;
use crate::place;
use crate::workspace::Workspace;
use spec_lang_ir::{DeclRef, NameTarget, Program};
use spec_lang_syntax::Span;
use spec_lang_verbs::names::Named;
use spec_lang_wire::{Json, Object};
use std::path::Path;

/// `textDocument/prepareCallHierarchy`: what stands here, when it can be called.
pub(crate) fn prepare(w: &Workspace, word: &Word<'_>) -> Option<Json> {
    let Named::Name(NameTarget::Decl(d)) = word.what else { return None };
    let item = is_called(d).then(|| item(w, word.here.p, word.here.project.dir(), d)).flatten()?;
    Some([item].into_iter().collect())
}

fn is_called(d: DeclRef) -> bool {
    matches!(d, DeclRef::Fn(_) | DeclRef::Rule(_) | DeclRef::Event(_))
}

/// `callHierarchy/incomingCalls`.
pub(crate) fn incoming(w: &Workspace, item: &Json) -> Option<Json> {
    let (dir, p, d) = of_item(w, item)?;
    let one = |from: DeclRef| {
        let ranges = calls(w, p, from).filter(|(to, _)| *to == d).map(|(_, range)| range).collect::<Vec<_>>();
        let caller = self::item(w, p, dir, from).filter(|_| !ranges.is_empty())?;
        Some(Object::new().set("from", caller).set("fromRanges", ranges))
    };
    Some(p.own().filter(|x| !p.is_part(*x)).filter_map(one).collect())
}

/// `callHierarchy/outgoingCalls`.
pub(crate) fn outgoing(w: &Workspace, item: &Json) -> Option<Json> {
    let (dir, p, d) = of_item(w, item)?;
    let mut all: Vec<(DeclRef, Vec<Object>)> = Vec::new();
    for (to, range) in calls(w, p, d) {
        match all.iter_mut().find(|(known, _)| *known == to) {
            Some((_, ranges)) => ranges.push(range),
            None => all.push((to, vec![range])),
        }
    }
    let one = |(to, ranges): (DeclRef, Vec<Object>)| {
        Some(Object::new().set("to", self::item(w, p, dir, to)?).set("fromRanges", ranges))
    };
    Some(all.into_iter().filter_map(one).collect())
}

/// The words of a declaration that call something, in the order written.
fn calls<'w>(w: &'w Workspace, p: &'w Program, d: DeclRef) -> impl Iterator<Item = (DeclRef, Object)> {
    let of = p.info(d);
    let in_it = move |at: Span| at != of.name_span && p.is_of(d, at);
    p.names_in(of.span).filter_map(move |n| match n.to {
        NameTarget::Decl(to) if is_called(to) && in_it(n.span) => {
            let now = w.now(p, n.span)?;
            Some((to, place::range(&now.text, now.lo, now.hi)))
        }
        _ => None,
    })
}

/// What an item was made of: its project, the program of now, the declaration.
fn of_item<'w>(w: &'w Workspace, item: &Json) -> Option<(&'w Path, &'w Program, DeclRef)> {
    let text = |key: &str| item.get("data")?.get(key)?.as_str();
    let (dir, decl) = (text("project")?, text("decl")?);
    let (project, p) = w.programs().find(|(project, _)| project.dir().to_string_lossy() == dir)?;
    Some((project.dir(), p, p.find_decl(decl).ok()?))
}

fn item(w: &Workspace, p: &Program, dir: &Path, d: DeclRef) -> Option<Object> {
    let info = p.info(d);
    let name = location(w, p, info.name_span)?;
    // While the declaration is being changed its name is what is left of it.
    let whole = location(w, p, info.span).unwrap_or_else(|| name.clone());
    let decl = p.qualified(info);
    let data = Object::new().set("project", dir.to_string_lossy().as_ref()).set("decl", &decl);
    Some(
        Object::new()
            .set("name", &info.name)
            .set("detail", format!("{} {decl}", p.written_kind(d)))
            .set("kind", outline::number(p.kind_of(d)))
            .set("uri", whole.get("uri")?.clone())
            .set("range", whole.get("range")?.clone())
            .set("selectionRange", name.get("range")?.clone())
            .set("data", data),
    )
}
