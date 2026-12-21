//! What a call needs, gives and touches: `@pre`, `@post`, `@guard`, `@fails`, `@uses`.

use super::{NoteSpec, note_args};
use crate::error::IrError;
use crate::ids::ModuleId;
use crate::lower::Lowerer;
use crate::lower::cx::R;
use spec_lang_syntax::ast;

pub(super) const SPECS: &[NoteSpec] = &[
    NoteSpec { name: "pre", on: &["fn", "rule", "task"], means_on: &[], repeats: false },
    NoteSpec { name: "post", on: &["fn", "rule", "task"], means_on: &[], repeats: false },
    NoteSpec { name: "guard", on: &["rule", "task"], means_on: &["rule"], repeats: true },
    NoteSpec { name: "fails", on: &["fn", "rule", "task"], means_on: &[], repeats: false },
    NoteSpec { name: "uses", on: &["fn", "rule", "task"], means_on: &["fn", "rule"], repeats: false },
];

impl Lowerer {
    /// `@uses(...)` as written. A label of a library's handler (`screen.write`)
    /// needs a `use` of a library that offers the handler.
    pub(crate) fn uses_of(&self, m: ModuleId, decl: &ast::Decl) -> R<Vec<String>> {
        let mut uses = Vec::new();
        for (_, args) in note_args(&decl.notes, "uses") {
            for a in args {
                let label = self.prog.snippet(a.value.span).to_string();
                let owner = self.prog.handlers.iter().find(|h| h.labels.contains(&label));
                if let Some(h) = owner
                    && self.visible_handler(m, &h.name, a.span)?.is_none()
                {
                    return Err(IrError::error(
                        "E-NAME-UNKNOWN",
                        a.span,
                        format!("`{label}` comes from the `{}` library: add `use {};`", h.library, h.library),
                    ));
                }
                uses.push(label);
            }
        }
        Ok(uses)
    }
}
