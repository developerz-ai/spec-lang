//! Above each declaration with checks: how they do, and a word to run them now, on the text as it stands.

use crate::checks::Ended;
use crate::state::State;
use crate::view::{Places, file_at};
use crate::workspace::{Doc, Workspace};
use spec_lang_ir::DeclRef;
use spec_lang_testing::{Status, checks_of};
use spec_lang_wire::{Json, Object};

/// The command of a lens, with the document and the declaration.
pub(crate) const RUN: &str = "spec-lang.run";

pub(crate) fn lenses(w: &Workspace, doc: &Doc) -> Json {
    let state = w.state(doc);
    let Some((state, p)) = state.and_then(|s| Some((s, s.program.as_ref()?.program()))) else { return Json::Null };
    let file = crate::uri::path(&doc.uri).and_then(|path| file_at(p, &path));
    let mut places = Places::of(w, p);
    let lens = |d: DeclRef| {
        let info = p.info(d);
        let count = Some(checks_of(p, d).len()).filter(|n| *n > 0 && Some(info.name_span.file) == file)?;
        let now = places.now(info.name_span)?;
        let decl = p.qualified(info);
        let arguments = Json::from_iter([Json::from(doc.uri.as_str()), Json::from(decl.as_str())]);
        let command =
            Object::new().set("title", title(state, &decl, count)).set("command", RUN).set("arguments", arguments);
        Some(Object::new().set("range", now.range).set("command", command))
    };
    p.own().filter_map(lens).collect()
}

fn title(state: &State, decl: &str, count: usize) -> String {
    let ended: &[Ended] = state.ended.get(decl).map_or(&[], Vec::as_slice);
    let not_green = |status: Status| ended.iter().filter(|e| e.status == status).count();
    let checks = |n: usize| if n == 1 { "1 check".to_string() } else { format!("{n} checks") };
    match (ended, not_green(Status::Fail), not_green(Status::Blocked)) {
        _ if ended.len() < count => {
            let going = if state.is_checking { "running" } else { "run" };
            format!("{going} {}", checks(count))
        }
        ([one], 0, 0) => format!("passes, {}", one.evidence),
        ([_], 0, _) => "blocked".into(),
        ([_], ..) => "fails".into(),
        (_, 0, 0) => format!("{} pass", checks(count)),
        (_, 0, blocked) => format!("{blocked} of {} blocked", checks(count)),
        (_, red, _) => format!("{red} of {} fail", checks(count)),
    }
}
