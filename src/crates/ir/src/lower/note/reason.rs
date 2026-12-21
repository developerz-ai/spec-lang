//! Why a declaration is as it is: `@why`, `@assume`.

use super::NoteSpec;
use crate::error::IrError;
use crate::lower::cx::R;
use crate::lower::text::note_text;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, ExprKind as AK};

pub(super) const SPECS: &[NoteSpec] = &[
    NoteSpec {
        name: "why",
        on: &["*"],
        means_on: &["type", "const", "state", "fn", "rule", "test", "law", "app"],
        repeats: false,
    },
    NoteSpec { name: "assume", on: &["*"], means_on: &[], repeats: false },
];

/// The text of a `@why("...")` note and where the note stands, if the declaration has one.
pub(crate) fn why_of(decl: &ast::Decl) -> R<Option<(String, Span)>> {
    let Some(note) = decl.notes.iter().find(|n| n.path.dotted() == "why") else { return Ok(None) };
    match note.args.iter().flatten().next().map(|a| &a.value.kind) {
        Some(AK::Text(t)) if t.prefix.is_none() => match note_text(&t.raw) {
            Ok(why) => Ok(Some((why, note.span))),
            Err(what) => Err(IrError::unsupported(t.span, format!("{what} in a note's text"))),
        },
        _ => Ok(None),
    }
}
