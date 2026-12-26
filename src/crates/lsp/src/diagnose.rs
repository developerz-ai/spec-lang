//! What is wrong, as an editor shows it, and the edits that would mend it ([`crate::act`] offers them).

use crate::checks::Ended;
use crate::place;
use spec_lang_diag::{Diag, Edit, Saw, Severity};
use spec_lang_ir::Program;
use spec_lang_syntax::{SourceMap, Span};
use spec_lang_verbs::Project;
use spec_lang_wire::Object;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Where each code has a page: what it means, a program that has it, and what mends that.
const PAGES: &str = "https://developerz-ai.github.io/spec-lang/errors/";

/// A diagnostic, and the text it is about.
pub(crate) struct Found {
    /// `None` for one about no text.
    pub(crate) path: Option<PathBuf>,
    pub(crate) diagnostic: Object,
    /// What would mend it, each with what it does.
    pub(crate) fixes: Vec<Fix>,
    pub(crate) span: Option<Span>,
    pub(crate) code: &'static str,
    /// The declaration whose check found it.
    pub(crate) check_of: Option<String>,
    /// That check.
    pub(crate) check: Option<String>,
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
        let diagnostic = shown(&d, place::range("", 0, 0));
        Found { path: None, diagnostic, fixes: Vec::new(), span: None, code: d.code, check_of: None, check: None }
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
    let sure =
        (!d.edits.is_empty()).then(|| Some(Fix { title: title(d, sources), sure: true, edits: edits(&d.edits)? }));
    let ran = d.fixes.iter().map(|f| Some(Fix { title: f.does.clone(), sure: true, edits: edits(&f.edits)? }));
    let offered = d.alternatives.iter().filter(|a| !a.edits.is_empty());
    let offered = offered.map(|a| Some(Fix { title: a.does.clone(), sure: false, edits: edits(&a.edits)? }));
    let fixes = sure.into_iter().chain(ran).chain(offered).flatten().collect();
    let diagnostic = shown(d, place::range(&file.text, span.lo, span.hi));
    let path = Some(PathBuf::from(&file.path));
    Some(Found { path, diagnostic, fixes, span: Some(span), code: d.code, check_of: None, check: None })
}

/// What a check found. The test that shows a broken law can be put below it.
pub(crate) fn found_by(project: &Project, p: &Program, ended: &Ended) -> Option<Found> {
    let d = ended.diag.as_ref()?;
    let mut found = found(project, &p.sources, d)?;
    found.check_of = Some(ended.decl.clone());
    found.check = Some(ended.name.clone());
    let law = p.find_decl(&ended.decl).ok().map(|law| p.info(law).span);
    let test = d.counterexample.as_ref().and_then(|c| c.test.as_ref());
    if let (Some(test), Some(at)) = (test, law)
        && let Some(file) = p.sources.get(at.file)
    {
        let below = place::edit(&file.text, at.hi, at.hi, &format!("\n\n{test}"));
        found.fixes.push(Fix {
            title: "Keep this run as a test".into(),
            sure: false,
            edits: BTreeMap::from([(PathBuf::from(&file.path), vec![below])]),
        });
    }
    Some(found)
}

/// What the edits of a diagnostic do.
fn title(d: &Diag, sources: &SourceMap) -> String {
    let quote = |text: &str| {
        let line = text.trim().lines().next().unwrap_or("").trim();
        if text.trim().lines().count() > 1 { format!("`{line} ..`") } else { format!("`{line}`") }
    };
    match d.edits.as_slice() {
        _ if d.code == "E-MATCH-MISSING" => "Write the arms that are missing".into(),
        [one] if one.text.is_empty() => format!("Take out {}", quote(sources.slice(one.span))),
        [one] if one.span.lo == one.span.hi => format!("Add {}", quote(&one.text)),
        [one] => format!("Write {}", quote(&one.text)),
        edits => format!("Make the {} edits this needs", edits.len()),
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
        .set("codeDescription", Object::new().set("href", format!("{PAGES}{}", d.code)))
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
        lines.extend(c.test.as_ref().map(|test| format!("as a test:\n{test}")));
    }
    lines.extend(d.notes.iter().cloned());
    lines.join("\n")
}
