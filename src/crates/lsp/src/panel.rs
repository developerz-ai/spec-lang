//! What an editor with a place for checks is told of them: all there are in a project and how each ended, and where none
//! of them went; the story of a red one; a diagram. No part of the Language Server Protocol, so only a client that says it hears it gets it.

use crate::navigate::stories;
use crate::state::State;
use crate::uri;
use crate::view::{Now, Places};
use crate::workspace::Workspace;
use spec_lang_ir::{DeclRef, Program};
use spec_lang_syntax::Span;
use spec_lang_testing::{Coverage, plan, rows_of};
use spec_lang_view::{DiagramKind, Format, Inputs};
use spec_lang_wire::rpc::notification;
use spec_lang_wire::{Json, Object};
use std::collections::BTreeMap;
use std::path::Path;

/// `spec-lang/checks`: what there is to run in a project, and how it ended.
pub(crate) fn checks(w: &Workspace, dir: &Path, state: &State) -> Option<Json> {
    let p = state.program.as_ref()?.program();
    let project = &state.read.as_ref()?.0;
    let is_its = |d: &DeclRef| p.sources.get(p.info(*d).span.file).is_some_and(|f| project.path_of(&f.path).is_some());
    let mut places = Places::of(w, p);
    let all: Json = plan(p).into_iter().filter(is_its).filter_map(|d| checked(&mut places, state, p, d)).collect();
    let params = Object::new()
        .set("project", uri::uri(dir))
        .set("sound", state.sound().is_ok())
        .set("running", state.is_checking)
        .set("checks", all);
    Some(notification("spec-lang/checks", params))
}

fn checked(places: &mut Places<'_>, state: &State, p: &Program, d: DeclRef) -> Option<Object> {
    let info = p.info(d);
    let name = places.now(info.name_span)?;
    let decl = p.qualified(info);
    let kind = spec_lang_testing::checks_of(p, d).first()?.kind().as_str();
    let row = |span: &Span| {
        let range = places.now(*span)?.range;
        let label = p.snippet(*span).split_whitespace().collect::<Vec<_>>().join(" ");
        Some(Object::new().set("label", label).set("range", range))
    };
    let rows: Json = rows_of(p, d).iter().filter_map(row).collect();
    let ended = state.ended.get(&decl).into_iter().flatten().map(|e| {
        let end = Object::new().set_opt("row", e.row).set("status", e.status.as_str().to_lowercase());
        let end = end.set("evidence", &e.evidence);
        let Some(d) = &e.diag else { return end };
        let at = d.span.and_then(|span| places.now(span));
        end.set("message", &d.message)
            .set_opt("expected", d.expected.as_ref())
            .set_opt("found", d.found.as_ref())
            .set_opt("at", at.map(Now::location))
    });
    Some(
        Object::new()
            .set("decl", &decl)
            .set("name", &info.name)
            .set("module", &p.module(info.module).name)
            .set("kind", kind)
            .set("uri", name.uri)
            .set("range", name.range)
            .set("rows", rows)
            .set("ended", ended.collect::<Json>()),
    )
}

/// `spec-lang/coverage`: each body and each choice of the project, with the ways that some check went and those that
/// none did.
pub(crate) fn coverage(w: &Workspace, dir: &Path, p: &Program, found: &Coverage) -> Json {
    let mut files: BTreeMap<String, Vec<Object>> = BTreeMap::new();
    let mut places = Places::of(w, p);
    for x in &found.looked_at {
        if let Some(now) = places.now(x.at) {
            let point = Object::new().set("what", x.what.as_str()).set("range", now.range);
            let point = point.set("went", Json::from_iter(x.went.iter().copied()));
            files.entry(now.uri).or_default().push(point.set("missing", Json::from_iter(x.missing.iter().copied())));
        }
    }
    let file = |(uri, points): (String, Vec<Object>)| Object::new().set("uri", uri).set("points", points);
    let files: Json = files.into_iter().map(file).collect();
    notification("spec-lang/coverage", Object::new().set("project", uri::uri(dir)).set("files", files))
}

/// How the red checks of a declaration came to be so, in Markdown; null while none is red or nobody knows yet.
pub(crate) fn story(w: &Workspace, uri: &str, decl: &str) -> Json {
    let told = w.doc(uri).and_then(|doc| stories(w.state(doc)?, decl));
    told.map_or(Json::Null, |text| Object::new().set("title", decl).set("markdown", text).into())
}

/// A diagram of the project of a document, as `spec-lang view --as diagram --format json` gives it.
pub(crate) fn diagram(w: &Workspace, uri: &str, kind: &str, subject: Option<&str>) -> Result<Json, String> {
    let state = w.doc(uri).and_then(|doc| w.state(doc)).ok_or("this file is not open")?;
    let p = state.program.as_ref().ok_or("the program has never loaded")?.program();
    let kind = DiagramKind::parse(kind).map_err(|e| e.to_string())?;
    let drawn =
        spec_lang_view::diagram(p, kind, subject, Format::Json, Inputs::default()).map_err(|e| e.to_string())?;
    Json::parse(&drawn).map_err(|e| e.to_string())
}
