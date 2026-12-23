//! What is wrong, as an editor shows it, and the edits that would mend it.

use crate::checks::Ended;
use crate::place;
use crate::workspace::{Doc, Workspace};
use spec_lang_diag::{Diag, Edit, Saw, Severity};
use spec_lang_ir::Program;
use spec_lang_syntax::{SourceMap, Span};
use spec_lang_verbs::Project;
use spec_lang_wire::{Json, Object};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// A diagnostic, and the text it is about.
pub(crate) struct Found {
    /// `None` for one about no text.
    pub(crate) path: Option<PathBuf>,
    pub(crate) diagnostic: Object,
    /// What would mend it, each with what it does.
    pub(crate) fixes: Vec<Fix>,
    pub(crate) span: Option<Span>,
    /// The declaration whose check found it.
    pub(crate) check_of: Option<String>,
}

pub(crate) struct Fix {
    pub(crate) title: String,
    /// The only answer there is.
    pub(crate) sure: bool,
    /// By file, in the form of the protocol.
    pub(crate) edits: BTreeMap<PathBuf, Vec<Object>>,
}

impl Found {
    pub(crate) fn nowhere(d: Diag) -> Found {
        let range = place::range("", 0, 0);
        Found { path: None, diagnostic: shown(&d, range), fixes: Vec::new(), span: None, check_of: None }
    }
}

/// A diagnostic of a project's program.
pub(crate) fn found(project: &Project, sources: &SourceMap, d: &Diag) -> Option<Found> {
    let Some(span) = d.span else { return Some(Found::nowhere(d.clone())) };
    let file = sources.get(span.file)?;
    // A library's file is no part of the project, and nobody here can change it.
    project.path_of(&file.path)?;
    let edits = |edits: &[Edit]| {
        let mut out: BTreeMap<PathBuf, Vec<Object>> = BTreeMap::new();
        for e in edits {
            let file = sources.get(e.span.file)?;
            let edit = place::edit(&file.text, e.span.lo, e.span.hi, &e.text);
            out.entry(PathBuf::from(&file.path)).or_default().push(edit);
        }
        Some(out)
    };
    let sure = (!d.edits.is_empty())
        .then(|| Some(Fix { title: title(&d.edits, sources), sure: true, edits: edits(&d.edits)? }));
    let ran = d.fixes.iter().map(|f| Some(Fix { title: f.does.clone(), sure: true, edits: edits(&f.edits)? }));
    let offered = d.alternatives.iter().filter(|a| !a.edits.is_empty());
    let offered = offered.map(|a| Some(Fix { title: a.does.clone(), sure: false, edits: edits(&a.edits)? }));
    let fixes = sure.into_iter().chain(ran).chain(offered).flatten().collect();
    let diagnostic = shown(d, place::range(&file.text, span.lo, span.hi));
    Some(Found { path: Some(PathBuf::from(&file.path)), diagnostic, fixes, span: Some(span), check_of: None })
}

/// What a check found. The test that shows a broken law can be put below it.
pub(crate) fn found_by(project: &Project, p: &Program, ended: &Ended) -> Option<Found> {
    let d = ended.diag.as_ref()?;
    let mut found = found(project, &p.sources, d)?;
    found.check_of = Some(ended.decl.clone());
    let law = p.find_decl(&ended.decl).ok().map(|law| p.info(law).span);
    if let (Some(c), Some(at)) = (&d.counterexample, law)
        && let Some(file) = p.sources.get(at.file)
    {
        let below = place::edit(&file.text, at.hi, at.hi, &format!("\n\n{}", c.test));
        found.fixes.push(Fix {
            title: "Keep this run as a test".into(),
            sure: false,
            edits: BTreeMap::from([(PathBuf::from(&file.path), vec![below])]),
        });
    }
    Some(found)
}

fn title(edits: &[Edit], sources: &SourceMap) -> String {
    let quote = |text: &str| {
        let line = text.trim().lines().next().unwrap_or("").trim();
        if text.trim().lines().count() > 1 { format!("`{line} ..`") } else { format!("`{line}`") }
    };
    match edits {
        [one] if one.text.is_empty() => format!("Take out {}", quote(sources.slice(one.span))),
        [one] if one.span.lo == one.span.hi => format!("Add {}", quote(&one.text)),
        [one] => format!("Write {}", quote(&one.text)),
        _ => format!("Make the {} edits this needs", edits.len()),
    }
}

fn shown(d: &Diag, range: Object) -> Object {
    let severity = match d.severity {
        Severity::Error | Severity::Failure => 1,
        Severity::Warning => 2,
        Severity::Blocked => 3,
    };
    Object::new()
        .set("range", range)
        .set("severity", severity)
        .set("code", d.code)
        .set("source", "spec-lang")
        .set("message", message(d))
}

/// What the text under the message says, without the source, which the editor shows.
fn message(d: &Diag) -> String {
    let mut lines = vec![match &d.at {
        Some(at) => format!("{at}: {}", d.message),
        None => d.message.clone(),
    }];
    if let Some(input) = &d.input {
        lines.push(format!("input: {input}"));
    }
    let values = [("expected", &d.expected), ("found", &d.found)];
    lines.extend(values.iter().filter_map(|(name, v)| Some(format!("{name}: {}", v.as_ref()?))));
    lines.extend(d.saw.iter().map(Saw::line));
    if let Some(c) = &d.counterexample {
        let start = c.start.world.iter().map(|(state, v)| format!("{state} = {v}")).collect::<Vec<_>>().join(", ");
        lines.push(format!("start: {start}"));
        for (i, call) in c.trace.iter().enumerate() {
            let broke = if i + 1 == c.broke_at { "   <- broke here" } else { "" };
            lines.push(format!("call {}: {call}{broke}", i + 1));
        }
        lines.extend(c.changed.iter().map(|entry| format!("changed: {entry}")));
        lines.push(format!("as a test:\n{}", c.test));
    }
    lines.extend(d.notes.iter().cloned());
    lines.join("\n")
}

/// `textDocument/codeAction`: the edits for what is wrong in this range.
pub(crate) fn actions(w: &Workspace, doc: &Doc, lo: u32, hi: u32) -> Json {
    let Some(state) = w.state(doc) else { return Json::Arr(Vec::new()) };
    let own = crate::uri::path(&doc.uri);
    let there = |f: &&Found| f.path == own && f.span.is_some_and(|s| s.lo <= hi && lo <= s.hi);
    let action = |f: &Found, fix: &Fix| {
        let changes = fix.edits.iter().filter_map(|(path, edits)| Some((w.text(path)?.0, Json::from(edits.clone()))));
        Object::new()
            .set("title", &fix.title)
            .set("kind", "quickfix")
            .set("diagnostics", [f.diagnostic.clone()].into_iter().collect::<Json>())
            .set("isPreferred", fix.sure)
            .set("edit", Object::new().set("changes", changes.collect::<Object>()))
    };
    state.found.iter().filter(there).flat_map(|f| f.fixes.iter().map(move |fix| action(f, fix))).collect()
}
