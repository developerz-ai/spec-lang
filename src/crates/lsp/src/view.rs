//! A program as it last loaded beside the texts of now: where a place of one is in the other.

use crate::place::{Lines, Same};
use crate::state::State;
use crate::uri;
use crate::workspace::{Doc, Workspace};
use spec_lang_ir::{ModuleId, Program};
use spec_lang_syntax::ast::File;
use spec_lang_syntax::{FileId, Span};
use spec_lang_types::Typed;
use spec_lang_verbs::Project;
use spec_lang_wire::Object;
use std::collections::BTreeMap;
use std::path::Path;

/// A place in the program that a document's place is.
pub(crate) struct Here<'w> {
    pub(crate) state: &'w State,
    pub(crate) project: &'w Project,
    pub(crate) p: &'w Program,
    pub(crate) file: FileId,
    pub(crate) offset: u32,
}

/// A document beside its file in the program as that last loaded.
pub(crate) struct View<'w> {
    pub(crate) p: &'w Program,
    pub(crate) typed: &'w Typed,
    pub(crate) file: FileId,
    /// The tree of the file as the program has it, and the module that it is.
    pub(crate) tree: &'w File,
    pub(crate) home: ModuleId,
    pub(crate) lines: Lines<'w>,
    doc: &'w Doc,
    old: &'w str,
    same: Same,
}

impl<'w> View<'w> {
    pub(crate) fn of(doc: &'w Doc, path: &Path, state: &'w State) -> Option<View<'w>> {
        let known = state.program.as_ref()?;
        let p = known.program();
        let file = file_at(p, path)?;
        let trees = p.modules.iter().filter_map(|m| Some((m.id, m.ast.as_deref()?)));
        let (home, tree) = trees.into_iter().find(|(_, tree)| tree.span.file == file)?;
        let old = p.sources.get(file)?.text.as_str();
        let (same, lines) = (Same::of(old, &doc.text), Lines::of(&doc.text));
        Some(View { p, typed: known.typed(), file, tree, home, lines, doc, old, same })
    }

    /// Where a span of the file is in the document; `None` where the text has changed since.
    pub(crate) fn now(&self, span: Span) -> Option<(u32, u32)> {
        let moved = |offset| self.same.moved(offset, self.old, &self.doc.text);
        let (lo, hi) = (moved(span.lo)?, moved(span.hi)?);
        // What was between the two ends is what is between them now.
        (hi.checked_sub(lo)? == span.hi - span.lo).then_some((lo, hi))
    }
}

/// Where a span of a program is now.
pub(crate) struct Now {
    pub(crate) uri: String,
    pub(crate) range: Object,
}

impl Now {
    pub(crate) fn location(self) -> Object {
        Object::new().set("uri", self.uri).set("range", self.range)
    }
}

/// Where spans of a program are in the texts of now, for one answer: a file is laid beside its document once, however
/// many of its spans are asked for.
pub(crate) struct Places<'w> {
    w: &'w Workspace,
    p: &'w Program,
    /// `None`: nobody has a text for it.
    files: BTreeMap<FileId, Option<Beside<'w>>>,
}

/// A file as the program has it, and its text of now.
struct Beside<'w> {
    uri: String,
    old: &'w str,
    lines: Lines<'w>,
    same: Same,
}

impl<'w> Places<'w> {
    pub(crate) fn of(w: &'w Workspace, p: &'w Program) -> Places<'w> {
        Places { w, p, files: BTreeMap::new() }
    }

    /// `None` where the text has changed since, and in what has no file.
    pub(crate) fn now(&mut self, span: Span) -> Option<Now> {
        let (w, p) = (self.w, self.p);
        let file = self.files.entry(span.file).or_insert_with(|| Beside::of(w, p, span.file)).as_ref()?;
        let moved = |offset: u32| file.same.moved(offset, file.old, file.lines.text());
        Some(Now { uri: file.uri.clone(), range: file.lines.range(moved(span.lo)?, moved(span.hi)?) })
    }
}

impl<'w> Beside<'w> {
    fn of(w: &'w Workspace, p: &'w Program, file: FileId) -> Option<Beside<'w>> {
        let source = p.sources.get(file)?;
        let path = std::path::absolute(&source.path).ok()?;
        let old = source.text.as_str();
        let (uri, now) = match w.doc_at(&path) {
            Some(doc) => (doc.uri.clone(), doc.text.as_str()),
            None => (path.is_file().then(|| uri::uri(&path))?, old),
        };
        Some(Beside { uri, old, lines: Lines::of(now), same: Same::of(old, now) })
    }
}

/// The file of a program that was read from `path`.
pub(crate) fn file_at(p: &Program, path: &Path) -> Option<FileId> {
    let files = p.modules.iter().filter_map(|m| Some(m.ast.as_ref()?.span.file));
    files.into_iter().find(|f| p.sources.get(*f).is_some_and(|s| Path::new(&s.path) == path))
}
