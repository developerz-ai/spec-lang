//! What a word means: its declaration, its uses, what is said of it, and another name for it.

use crate::place;
use crate::workspace::{Here, Workspace};
use spec_lang_ir::{DeclRef, NameTarget, Program};
use spec_lang_ledger::Lock;
use spec_lang_syntax::Span;
use spec_lang_verbs::names::{Named, at, declared, rename, type_at, type_of_local, uses};
use spec_lang_verbs::view::card;
use spec_lang_wire::{Json, Object};
use std::collections::BTreeMap;
use std::path::Path;

/// How much of a declaration a hover shows.
const LINES: usize = 16;

/// The word at a place, what it means, and the place.
pub(crate) struct Word<'w> {
    here: Here<'w>,
    what: Named,
    span: Span,
}

pub(crate) fn word<'w>(w: &'w Workspace, uri: &str, offset: u32) -> Option<Word<'w>> {
    let here = w.here(uri, offset)?;
    let (what, span) = at(here.p, here.file, here.offset)?;
    Some(Word { here, what, span })
}

/// What is said of a word that no declaration of the program gives: the member of a value, `size` in `tasks.size`.
pub(crate) fn hover_type(w: &Workspace, uri: &str, offset: u32) -> Option<Json> {
    let here = w.here(uri, offset)?;
    let (ty, span) = type_at(here.p, here.file, here.offset)?;
    let now = w.now(here.p, span)?;
    let text = here.p.snippet(span);
    let shown = if text.contains('\n') { ty } else { format!("{text}: {ty}") };
    let contents = Object::new().set("kind", "markdown").set("value", format!("```slg\n{shown}\n```"));
    Some(Object::new().set("contents", contents).set("range", place::range(&now.text, now.lo, now.hi)).into())
}

fn location(w: &Workspace, p: &Program, span: Span) -> Option<Object> {
    let now = w.now(p, span)?;
    Some(Object::new().set("uri", now.uri).set("range", place::range(&now.text, now.lo, now.hi)))
}

impl Word<'_> {
    pub(crate) fn definition(&self, w: &Workspace) -> Option<Json> {
        let p = self.here.p;
        Some(location(w, p, declared(p, self.what)?)?.into())
    }

    /// Every use, and the declaration when it is asked for.
    pub(crate) fn references(&self, w: &Workspace, with_declaration: bool) -> Result<Json, String> {
        let p = self.here.p;
        let declared = declared(p, self.what);
        let all = uses(p, self.what)?.into_iter().filter(|s| with_declaration || Some(*s) != declared);
        Ok(all.filter_map(|s| location(w, p, s)).collect())
    }

    pub(crate) fn hover(&self, w: &Workspace) -> Option<Json> {
        let now = w.now(self.here.p, self.span)?;
        let contents = Object::new().set("kind", "markdown").set("value", self.said());
        Some(Object::new().set("contents", contents).set("range", place::range(&now.text, now.lo, now.hi)).into())
    }

    fn said(&self) -> String {
        let p = self.here.p;
        let fenced = |text: &str| format!("```slg\n{text}\n```");
        match self.what {
            Named::Name(NameTarget::Decl(d)) => self.said_of(d).unwrap_or_default(),
            Named::Name(NameTarget::Module(m)) => fenced(&format!("use {};", p.module(m).name)),
            Named::Name(NameTarget::Op(e)) => {
                let kind = p.effect_op(e).map_or("operation", |op| if op.params.is_some() { "call" } else { "value" });
                format!(
                    "{}\n\nA {kind} of the handler `{}`.",
                    fenced(&p.effect_name(e)),
                    p.effect_name(e).split('.').next().unwrap_or("")
                )
            }
            Named::Name(NameTarget::Variant(t, _)) => {
                let of = p.qualified(p.info(DeclRef::Type(t)));
                format!("{}\n\nA variant of `{of}`.", fenced(p.snippet(self.span)))
            }
            Named::Name(NameTarget::Local(bound)) => match type_of_local(p, bound) {
                Some(ty) => format!("{}\n\n{}", fenced(&format!("{}: {ty}", p.snippet(bound))), fenced(line(p, bound))),
                None => fenced(line(p, bound)),
            },
            Named::Param(_, bound) | Named::Field(_, bound) => {
                let holder = p.own().find(|d| holds(p.info(*d).span, bound)).map(|d| p.qualified(p.info(d)));
                format!("{}\n\nOf `{}`.", fenced(line(p, bound)), holder.unwrap_or_default())
            }
        }
    }

    fn said_of(&self, d: DeclRef) -> Option<String> {
        let p = self.here.p;
        let name = p.qualified(p.info(d));
        let source = p.snippet(p.info(d).span);
        let mut lines: Vec<&str> = source.lines().take(LINES).collect();
        if source.lines().count() > LINES {
            lines.push("..");
        }
        let mut out = format!("```slg\n{}\n```", lines.join("\n"));
        if let Ok(card) = card(p, &name) {
            out += &format!("\n\n`{name}`: {}", counted(card.checks.len(), "check reaches", "checks reach"));
            out += &format!(" it, {} it.", counted(card.named_by.len(), "declaration names", "declarations name"));
        }
        Some(out)
    }

    /// Where the word stands, when it can have another name.
    pub(crate) fn to_rename(&self, w: &Workspace) -> Option<Json> {
        let p = self.here.p;
        declared(p, self.what)
            .filter(|s| p.sources.get(s.file).is_some_and(|f| self.here.project.path_of(&f.path).is_some()))?;
        let now = w.now(p, self.span)?;
        Some(place::range(&now.text, now.lo, now.hi).into())
    }

    /// The edits that call it `to` everywhere, when `spec-lang edit --rename` would. The lock file of a project that
    /// has one says what a declaration was called before.
    pub(crate) fn rename(&self, w: &Workspace, to: &str) -> Result<Json, String> {
        let p = self.here.p;
        let (project, unwritten) = self.here.state.read.as_ref().ok_or("the project cannot be read")?;
        let loaded = project
            .load(unwritten)
            .map_err(|_| "the program does not load, so nobody knows every place that means it: mend that first")?;
        let texts = rename(project, unwritten, &loaded, self.what, to).map_err(|refused| {
            let errors: Vec<&str> = refused.errors.iter().map(|d| d.message.as_str()).collect();
            errors.join("\n")
        })?;
        let mut changes: BTreeMap<String, Vec<Object>> = BTreeMap::new();
        for now in uses(p, self.what)?.into_iter().filter_map(|s| w.now(p, s)) {
            changes.entry(now.uri).or_default().push(place::edit(&now.text, now.lo, now.hi, to));
        }
        if let Some(Some(lock)) = texts.get(Path::new(Lock::FILE))
            && let Some((uri, now)) = w.text(&project.dir().join(Lock::FILE))
        {
            changes.entry(uri).or_default().extend(place::change(&now, lock));
        }
        let changes: Object = changes.into_iter().map(|(uri, edits)| (uri, Json::from(edits))).collect();
        Ok(Object::new().set("changes", changes).into())
    }
}

fn holds(outer: Span, inner: Span) -> bool {
    outer.file == inner.file && outer.lo <= inner.lo && inner.hi <= outer.hi
}

/// The line a span starts in.
fn line(p: &Program, span: Span) -> &str {
    let text = p.sources.get(span.file).map_or("", |f| f.text.as_str());
    let start = text.get(..span.lo as usize).and_then(|t| t.rfind('\n')).map_or(0, |i| i + 1);
    text[start..].lines().next().unwrap_or("").trim()
}

fn counted(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}
