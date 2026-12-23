//! What data is, wherever it flows: `@pii`, `@secret`, `@tenant`.

use super::NoteSpec;
use super::args::{NoteScope, Takes};
use crate::ids::ModuleId;
use crate::lower::Lowerer;
use crate::lower::cx::R;
use crate::program::Label;
use spec_lang_syntax::ast;

/// What holds a value.
const PLACES: &[&str] = &["type", "state", "field", "parameter"];

pub(super) const SPECS: &[NoteSpec] = &[
    NoteSpec { name: "pii", takes: Takes::Nothing, on: PLACES, means_on: PLACES, repeats: false },
    NoteSpec { name: "secret", takes: Takes::Nothing, on: PLACES, means_on: PLACES, repeats: false },
    NoteSpec {
        name: "tenant",
        takes: Takes::one("whose it is"),
        on: &["type", "state", "rule"],
        means_on: &[],
        repeats: false,
    },
];

/// `@pii` and `@secret` among `notes`, in their order.
pub(super) fn labels(notes: &[ast::Note]) -> Vec<Label> {
    let one = |n: &ast::Note| match n.path.dotted().as_str() {
        "pii" => Some(Label::Pii),
        "secret" => Some(Label::Secret),
        _ => None,
    };
    notes.iter().filter_map(one).collect()
}

impl Lowerer {
    /// The labels on `p`, a `field` or a `parameter`. No other note means anything there.
    pub(crate) fn labels_on(&mut self, module: ModuleId, kind: &str, p: &ast::Param) -> R<Vec<Label>> {
        self.notes(NoteScope { module, decl: None }, kind, &p.notes)?;
        Ok(labels(&p.notes))
    }
}
