//! A program as it last loaded beside the texts of now: where a place of one is in the other.

use crate::place::{Lines, Same};
use crate::state::State;
use crate::workspace::Doc;
use spec_lang_ir::Program;
use spec_lang_syntax::ast::File;
use spec_lang_syntax::{FileId, Span};
use spec_lang_types::Typed;
use spec_lang_verbs::Project;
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
    /// The tree of the file as the program has it.
    pub(crate) tree: &'w File,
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
        let tree = p.modules.iter().filter_map(|m| m.ast.as_deref()).find(|tree| tree.span.file == file)?;
        let old = p.sources.get(file)?.text.as_str();
        let (same, lines) = (Same::of(old, &doc.text), Lines::of(&doc.text));
        Some(View { p, typed: known.typed(), file, tree, lines, doc, old, same })
    }

    /// Where a span of the file is in the document; `None` where the text has changed since.
    pub(crate) fn now(&self, span: Span) -> Option<(u32, u32)> {
        let moved = |offset| self.same.moved(offset, self.old, &self.doc.text);
        let (lo, hi) = (moved(span.lo)?, moved(span.hi)?);
        // What was between the two ends is what is between them now.
        (hi.checked_sub(lo)? == span.hi - span.lo).then_some((lo, hi))
    }
}

/// The file and text a span of a program is in now, and the span there.
pub(crate) struct Now {
    pub(crate) uri: String,
    pub(crate) text: String,
    pub(crate) lo: u32,
    pub(crate) hi: u32,
}

/// The file of a program that was read from `path`.
pub(crate) fn file_at(p: &Program, path: &Path) -> Option<FileId> {
    let files = p.modules.iter().filter_map(|m| Some(m.ast.as_ref()?.span.file));
    files.into_iter().find(|f| p.sources.get(*f).is_some_and(|s| Path::new(&s.path) == path))
}
