//! Who calls a `fn`, a rule or a task, and what it calls. A test, a law and an app call too, and so does whoever emits
//! an event that something waits for.

use crate::navigate::Word;
use crate::outline;
use crate::view::Places;
use crate::workspace::Workspace;
use spec_lang_ir::{DeclRef, NameTarget, Program};
use spec_lang_syntax::Span;
use spec_lang_verbs::names::Named;
use spec_lang_wire::{Json, Object};
use std::path::Path;

/// `textDocument/prepareCallHierarchy`: what stands here, when it can be called.
pub(crate) fn prepare(w: &Workspace, word: &Word<'_>) -> Option<Json> {
    let Named::Name(NameTarget::Decl(d)) = word.what else { return None };
    let item = is_called(d)
        .then(|| item(&mut Places::of(w, word.here.p), word.here.p, word.here.project.dir(), d))
        .flatten()?;
    Some([item].into_iter().collect())
}

fn is_called(d: DeclRef) -> bool {
    matches!(d, DeclRef::Fn(_) | DeclRef::Rule(_) | DeclRef::Event(_))
}

/// `callHierarchy/incomingCalls`.
pub(crate) fn incoming(w: &Workspace, item: &Json) -> Option<Json> {
    let (dir, p, d) = of_item(w, item)?;
    let mut places = Places::of(w, p);
    let one = |from: DeclRef| {
        let all = calls(&mut places, p, from).into_iter();
        let ranges = all.filter(|(to, _)| *to == d).map(|(_, range)| range).collect::<Vec<_>>();
        let caller = self::item(&mut places, p, dir, from).filter(|_| !ranges.is_empty())?;
        Some(Object::new().set("from", caller).set("fromRanges", ranges))
    };
    Some(p.own().filter(|x| !p.is_part(*x)).filter_map(one).collect())
}

/// `callHierarchy/outgoingCalls`.
pub(crate) fn outgoing(w: &Workspace, item: &Json) -> Option<Json> {
    let (dir, p, d) = of_item(w, item)?;
    let mut places = Places::of(w, p);
    let mut all: Vec<(DeclRef, Vec<Object>)> = Vec::new();
    for (to, range) in calls(&mut places, p, d) {
        match all.iter_mut().find(|(known, _)| *known == to) {
            Some((_, ranges)) => ranges.push(range),
            None => all.push((to, vec![range])),
        }
    }
    let one = |(to, ranges): (DeclRef, Vec<Object>)| {
        Some(Object::new().set("to", self::item(&mut places, p, dir, to)?).set("fromRanges", ranges))
    };
    Some(all.into_iter().filter_map(one).collect())
}

/// The words of a declaration that call something, in the order written.
fn calls(places: &mut Places<'_>, p: &Program, d: DeclRef) -> Vec<(DeclRef, Object)> {
    let of = p.info(d);
    let in_it = |at: Span| at != of.name_span && p.is_of(d, at);
    let mut all = Vec::new();
    for n in p.names_in(of.span) {
        if let NameTarget::Decl(to) = n.to
            && is_called(to)
            && in_it(n.span)
            && let Some(now) = places.now(n.span)
        {
            all.push((to, now.range));
        }
    }
    all
}

/// What an item was made of: its project, the program of now, the declaration.
fn of_item<'w>(w: &'w Workspace, item: &Json) -> Option<(&'w Path, &'w Program, DeclRef)> {
    let text = |key: &str| item.get("data")?.get(key)?.as_str();
    let (dir, decl) = (text("project")?, text("decl")?);
    let (project, p) = w.programs().find(|(project, _)| project.dir().to_string_lossy() == dir)?;
    Some((project.dir(), p, p.find_decl(decl).ok()?))
}

fn item(places: &mut Places<'_>, p: &Program, dir: &Path, d: DeclRef) -> Option<Object> {
    let info = p.info(d);
    let name = places.now(info.name_span)?;
    // While the declaration is being changed its name is what is left of it.
    let whole = places.now(info.span).map_or_else(|| name.range.clone(), |now| now.range);
    let decl = p.qualified(info);
    let data = Object::new().set("project", dir.to_string_lossy().as_ref()).set("decl", &decl);
    Some(
        Object::new()
            .set("name", &info.name)
            .set("detail", format!("{} {decl}", p.written_kind(d)))
            .set("kind", outline::number(p.kind_of(d)))
            .set("uri", name.uri)
            .set("range", whole)
            .set("selectionRange", name.range)
            .set("data", data),
    )
}
